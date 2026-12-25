//! What anybody may fetch.  Everything here can be kept by a cache in front:
//! pieces of picture for good, the rest for a second.
use crate::{chamber::Refuse, db::now as clock, Shared};
use axum::{body::Bytes, extract::{Path, Query, State}, http::{header, HeaderMap, StatusCode}, response::{IntoResponse, Response}, Json};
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

fn gone() -> Refuse { Refuse(StatusCode::NOT_FOUND, "There is nothing here.".into()) }
fn kept(r: impl IntoResponse, how: &'static str, kind: &'static str) -> Response { ([(header::CACHE_CONTROL, how), (header::CONTENT_TYPE, kind), (header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")], r).into_response() }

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
    Ok(json!({"title": m.title, "state": m.state, "began": m.began, "agenda": m.agenda, "lines": lines, "saying": saying, "sent": sent, "watching": watching}))
}
