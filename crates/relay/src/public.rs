//! What anybody may fetch.  Everything here can be kept by a cache in front:
//! pieces of picture for good, the rest for a second.
use crate::{archive::{self, in_video, is_cut}, chamber::Refuse, db::now as clock, Shared};
use axum::{body::Bytes, extract::{Path, Query, Request, State}, http::{header, HeaderMap, StatusCode}, response::{IntoResponse, Response}, Json};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{collections::HashMap, time::{Duration, Instant}};

/// Who has asked for the playlist of late, by a hash that is forgotten with them.
#[derive(Default)]
pub struct Watching { seen: HashMap<u64, Instant> }
/// More than this are not told apart, so that made-up addresses can't fill the memory.
const MOST: usize = 200_000;
impl Watching {
    fn saw(&mut self, who: u64) { if self.seen.len() < MOST || self.seen.contains_key(&who) { self.seen.insert(who, Instant::now()); } }
    pub fn count(&mut self) -> usize { self.seen.retain(|_, t| t.elapsed() < Duration::from_secs(20)); self.seen.len() }
}

pub fn gone() -> Refuse { Refuse(StatusCode::NOT_FOUND, "There is nothing here.".into()) }
pub fn kept(r: impl IntoResponse, how: &'static str, kind: &'static str) -> Response { ([(header::CACHE_CONTROL, how), (header::CONTENT_TYPE, kind), (header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")], r).into_response() }

pub async fn health(State(app): State<Shared>) -> Result<Json<Value>, Refuse> {
    app.db.places()?;
    Ok(Json(json!({"ok": true, "version": env!("CARGO_PKG_VERSION"), "live": app.live.lock().unwrap().values().filter(|s| !s.live.empty()).count()})))
}

#[derive(Deserialize)]
pub struct Block { #[serde(rename = "_HLS_msn")] msn: Option<u64>, #[serde(rename = "_HLS_part")] part: Option<usize> }

pub async fn playlist(State(app): State<Shared>, h: HeaderMap, Path(id): Path<String>, Query(q): Query<Block>) -> Result<Response, Refuse> {
    let live = app.live.lock().unwrap().get(&id).map(|s| s.live.clone()).filter(|l| !l.empty()).ok_or_else(gone)?;
    {
        use std::hash::{DefaultHasher, Hash, Hasher};
        let mut x = DefaultHasher::new();
        // The random name of this run keeps the number from being worked back to an address.
        (&live.run, h.get("x-forwarded-for").map(|v| v.as_bytes()), h.get("user-agent").map(|v| v.as_bytes())).hash(&mut x);
        app.viewers.lock().unwrap().entry(id).or_default().saw(x.finish());
    }
    if let Some(n) = q.msn {
        // One who asks for what is far ahead is not kept waiting.
        if n > live.head().0 + 2 { return Err(Refuse(StatusCode::BAD_REQUEST, "That is too far ahead.".into())) }
        live.wait(n, q.part).await;
        return Ok(kept(live.playlist(), "public, max-age=6", "application/vnd.apple.mpegurl"));
    }
    Ok(kept(live.playlist(), "public, max-age=1", "application/vnd.apple.mpegurl"))
}

pub async fn piece(State(app): State<Shared>, Path((id, run, file)): Path<(String, String, String)>) -> Result<Response, Refuse> {
    let live = app.live.lock().unwrap().get(&id).map(|s| s.live.clone()).filter(|l| l.run == run).ok_or_else(gone)?;
    Ok(kept(live.file(&file).ok_or_else(gone)?, "public, max-age=31536000, immutable", "video/mp4"))
}

/// How the meeting stands, and the words of the last minute and a half.  Made
/// once a second for everybody, however many ask.
pub async fn now(State(app): State<Shared>, Path(id): Path<String>) -> Result<Response, Refuse> {
    let answer = |b: Bytes| Ok(kept(b, "public, max-age=1", "application/json"));
    let mut made = app.now.lock().await;
    if let Some((at, b)) = made.get(&id) { if at.elapsed() < Duration::from_secs(1) { return answer(b.clone()) } }
    made.retain(|_, (at, _)| at.elapsed() < Duration::from_secs(1));
    let b = Bytes::from(standing(&app, &id)?.to_string());
    made.insert(id, (Instant::now(), b.clone()));
    answer(b)
}
fn standing(app: &Shared, id: &str) -> Result<Value, Refuse> {
    let m = app.db.meeting(id)?.filter(|m| !m.withdrawn).ok_or_else(gone)?;
    let from = clock().saturating_sub(m.began + 90_000);
    let lines = app.db.lines(id, from)?;
    let saying = app.saying.lock().unwrap().get(id).cloned();
    let sent = app.live.lock().unwrap().get(id).is_some_and(|s| !s.live.empty());
    let watching = app.viewers.lock().unwrap().get_mut(id).map_or(0, Watching::count);
    let planned = app.db.plan_of(id)?.map(|p| json!({"at": p.at, "room": p.room}));
    Ok(json!({"planned": planned, "title": m.title, "state": m.state, "began": m.began, "agenda": m.agenda, "item": m.item, "lines": lines, "saying": saying, "sent": sent, "watching": watching}))
}

// ---- the archive ----

/// A meeting as the public has it: every time is the video's.
fn told(m: &crate::db::Row) -> Value {
    let there = |t: u64| in_video(&m.spans, t).filter(|_| m.shown().is_some());
    json!({"id": m.id, "title": m.title, "began": m.began, "state": m.state, "archive": m.archive, "item": m.item.filter(|_| m.state != "ended"),
        "video": m.shown().map(|n| format!("/video/{}/{n}.mp4", m.id)), "captions": m.shown().map(|n| format!("/video/{}/{n}.vtt", m.id)), "length_ms": m.spans.last().map(|(_, there, long)| there + long), "captions_checked": m.captions_ok_at.is_some(),
        "agenda": m.agenda.iter().enumerate().map(|(n, i)| json!({"n": n + 1, "title": i.title, "at_ms": i.at_ms.filter(|t| !is_cut(&m.cuts, *t, *t + 1)).and_then(there)})).collect::<Vec<_>>()})
}
/// The lines the public may read, at the video's times.
pub fn readable(db: &crate::db::Db, m: &crate::db::Row) -> Result<Vec<svale_core::captions::Segment>, Refuse> { Ok(numbered(db, m)?.into_iter().map(|(_, l)| l).collect()) }
fn numbered(db: &crate::db::Db, m: &crate::db::Row) -> Result<Vec<(i64, svale_core::captions::Segment)>, Refuse> {
    Ok(db.lines_to_correct(&m.id)?.into_iter().filter(|(_, l, _)| !l.speaker.is_empty() || !l.text.starts_with('[')).filter(|(_, l, _)| !is_cut(&m.cuts, l.start_ms, l.end_ms)).filter_map(|(i, mut l, _)| {
        let (from, long) = (in_video(&m.spans, l.start_ms)?, l.end_ms - l.start_ms);
        (l.start_ms, l.end_ms) = (from, from + long);
        Some((i, l))
    }).collect())
}
fn seen(app: &Shared, id: &str) -> Result<crate::db::Row, Refuse> { app.db.meeting(id)?.filter(|m| !m.withdrawn).ok_or_else(gone) }

pub async fn meetings(State(app): State<Shared>, Path(slug): Path<String>) -> Result<Response, Refuse> {
    let p = app.db.place(&slug)?.ok_or_else(gone)?;
    let all: Vec<Value> = app.db.meetings(Some(p.id))?.iter().filter(|m| !m.withdrawn).map(told).collect();
    Ok(kept(Json(json!({"municipality": p.name, "archive": p.archive, "meetings": all})), "public, max-age=5", "application/json"))
}
pub async fn meeting(State(app): State<Shared>, Path(id): Path<String>) -> Result<Response, Refuse> {
    let m = seen(&app, &id)?;
    let mut v = told(&m);
    // Without a video there is nothing yet to check the words against.
    v["lines"] = if m.shown().is_some() { numbered(&app.db, &m)?.into_iter().map(|(i, l)| json!({"i": i, "start_ms": l.start_ms, "end_ms": l.end_ms, "speaker": l.speaker, "text": l.text})).collect() } else { json!([]) };
    Ok(kept(Json(v), "public, max-age=5", "application/json"))
}
/// How many a meeting can have waiting, and one sender can send in a while.
const TIPS: i64 = 200;
const EACH: usize = 20;
const WHILE: Duration = Duration::from_secs(600);
/// Who has sent tips of late, by a hash that is forgotten with them.
#[derive(Default)]
pub struct Senders { salt: std::hash::RandomState, sent: HashMap<u64, Vec<Instant>> }
impl Senders {
    fn may(&mut self, h: &HeaderMap) -> bool {
        use std::hash::BuildHasher;
        self.sent.retain(|_, t| { t.retain(|t| t.elapsed() < WHILE); !t.is_empty() });
        let who = self.salt.hash_one(h.get("x-forwarded-for").map(|v| v.as_bytes()));
        if self.sent.len() >= MOST && !self.sent.contains_key(&who) { return false }
        let t = self.sent.entry(who).or_default();
        if t.len() >= EACH { return false }
        t.push(Instant::now());
        true
    }
}
#[derive(Deserialize)]
pub struct Tip { line: i64, #[serde(default)] speaker: String, text: String }
/// Somebody says what a line should be.  The clerk decides.
pub async fn tip(State(app): State<Shared>, h: HeaderMap, Path(id): Path<String>, Json(t): Json<Tip>) -> Result<Json<Value>, Refuse> {
    let m = seen(&app, &id)?;
    if m.shown().is_none() || !app.db.places()?.iter().any(|p| p.id == m.place && p.look.suggestions) { return Err(gone()) }
    let tidy = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ");
    let (speaker, text) = (tidy(&t.speaker), tidy(&t.text));
    if text.is_empty() || text.chars().count() > 1000 || speaker.chars().count() > 100 { return Err(Refuse(StatusCode::BAD_REQUEST, "Write what was said, in at most 1000 letters.".into())) }
    let (_, l) = numbered(&app.db, &m)?.into_iter().find(|(i, _)| *i == t.line).ok_or_else(gone)?;
    if l.text == text && l.speaker == speaker { return Err(Refuse(StatusCode::BAD_REQUEST, "That is what the line says already.".into())) }
    if !app.senders.lock().unwrap().may(&h) || !app.db.tip(&id, t.line, &speaker, &text, TIPS)? { return Err(Refuse(StatusCode::TOO_MANY_REQUESTS, "Many suggestions are waiting. Try again later.".into())) }
    Ok(Json(json!({"ok": true})))
}
#[derive(Deserialize)]
pub struct Words { q: String }
pub async fn search(State(app): State<Shared>, Path(slug): Path<String>, Query(w): Query<Words>) -> Result<Response, Refuse> {
    let p = app.db.place(&slug)?.ok_or_else(gone)?;
    let hits: Vec<Value> = app.db.search(p.id, &w.q.chars().take(200).collect::<String>())?.into_iter().filter(|(m, _)| m.shown().is_some())
        .filter_map(|(m, l)| Some(json!({"meeting": m.id, "title": m.title, "began": m.began, "at_ms": in_video(&m.spans, l.start_ms)?, "speaker": l.speaker, "text": l.text}))).collect();
    Ok(kept(Json(json!({"hits": hits})), "public, max-age=5", "application/json"))
}
/// A clerk's leave to see a video the public may not, for some hours.
#[derive(Deserialize)]
pub struct Leave { til: Option<u64>, s: Option<String> }
fn leave(app: &Shared, id: &str, til: u64) -> String { crate::hooks::sign(&app.secret, til, id) }
/// Where a clerk finds the video.
pub fn for_clerk(app: &Shared, m: &crate::db::Row) -> Option<String> {
    let til = clock() + 12 * 3600 * 1000;
    m.video().map(|n| format!("/video/{}/{n}.mp4?til={til}&s={}", m.id, leave(app, &m.id, til)))
}
/// `3.mp4` or `3.vtt`: only the one that is right now.  A cache keeps them an
/// hour at most, which is how long something taken out can linger there.
pub async fn video(State(app): State<Shared>, Path((id, file)): Path<(String, String)>, Query(l): Query<Leave>, r: Request) -> Result<Response, Refuse> {
    let m = seen(&app, &id)?;
    let clerk = l.til.is_some_and(|til| til > clock() && l.s.as_deref() == Some(&leave(&app, &id, til)));
    let no = if clerk { m.video() } else { m.shown() }.ok_or_else(gone)?;
    if file == format!("{no}.vtt") { return Ok(kept(svale_core::captions::vtt(&readable(&app.db, &m)?), "public, max-age=60", "text/vtt; charset=utf-8")) }
    if file != format!("{no}.mp4") { return Err(gone()) }
    let path = archive::video(&app.data.join("meetings").join(&m.id), no);
    let sent = tower_http::services::ServeFile::new_with_mime(path, &"video/mp4".parse::<mime::Mime>().expect("a kind")).try_call(r).await?;
    let how = if clerk { "private, no-store" } else { "public, max-age=3600" };
    Ok(([(header::CACHE_CONTROL, how), (header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")], sent).into_response())
}
