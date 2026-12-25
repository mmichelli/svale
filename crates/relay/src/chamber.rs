//! The chambers: their connection, their files, and what others ask of them.
use crate::{db::{hex, secret, Place}, live::Live, OnLine, Sending, Shared};
use axum::{body::Bytes, extract::{ws::{Message, WebSocket}, Path, Query, State, WebSocketUpgrade}, http::{HeaderMap, StatusCode}, response::{IntoResponse, Response}, Json};
use futures_util::{SinkExt, StreamExt};
use serde::Deserialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{io::{Read, Seek, SeekFrom, Write}, sync::{atomic::{AtomicU64, Ordering}, Arc}, time::Duration};
use svale_core::{link::{After, FromChamber, FromServer}, meeting::State as S};

/// The most of a file sent at a time.
pub const CHUNK: usize = 8 << 20;
static NEXT: AtomicU64 = AtomicU64::new(1);

pub struct Refuse(pub StatusCode, pub String);
impl IntoResponse for Refuse { fn into_response(self) -> Response { (self.0, Json(json!({"error": self.1}))).into_response() } }
impl From<rusqlite::Error> for Refuse { fn from(e: rusqlite::Error) -> Refuse { eprintln!("svale-relay: {e}"); Refuse(StatusCode::INTERNAL_SERVER_ERROR, "Something went wrong here.".into()) } }
impl From<std::io::Error> for Refuse { fn from(e: std::io::Error) -> Refuse { eprintln!("svale-relay: {e}"); Refuse(StatusCode::INTERNAL_SERVER_ERROR, "The file can't be kept.".into()) } }

pub fn bearer(h: &HeaderMap) -> &str { h.get("authorization").and_then(|v| v.to_str().ok()).and_then(|v| v.strip_prefix("Bearer ")).unwrap_or_default() }
fn chamber(app: &Shared, h: &HeaderMap) -> Result<Place, Refuse> { app.db.chamber(bearer(h))?.ok_or(Refuse(StatusCode::UNAUTHORIZED, "This room key is not known.".into())) }
/// The organisation whose key this is, if the key may do `what`.  Every key may read.
pub fn may(app: &Shared, h: &HeaderMap, what: &str) -> Result<Place, Refuse> {
    let (p, can) = app.db.key(bearer(h))?.ok_or(Refuse(StatusCode::UNAUTHORIZED, "This key is not known.".into()))?;
    if what != READ && !can.iter().any(|c| c == what || c == "*") { return Err(Refuse(StatusCode::FORBIDDEN, if what == "*" { "This needs the admin key itself.".into() } else { format!("This key may not do that. It would need \"{what}\".") })) }
    Ok(p)
}
/// What a key can be given leave to do; reading comes with every key.
pub const CAN: &[(&str, &str)] = &[("timetable", "plan, change and cancel meetings"), ("captions", "correct captions and the agenda of a meeting that is over"), ("publish", "approve captions, take passages out and withdraw meetings"),
    ("room", "change the agenda, move between items and turn cameras during a meeting, and ask the person in the room to start"), ("look", "change how the public pages look and what they say"), ("settings", "change what is kept and shown, and which systems are told")];
pub const READ: &str = "read";

pub async fn connect(State(app): State<Shared>, h: HeaderMap, up: WebSocketUpgrade) -> Result<Response, Refuse> {
    let place = chamber(&app, &h)?;
    Ok(up.max_message_size(4 << 20).on_upgrade(move |ws| talk(app, place, ws)))
}

async fn talk(app: Shared, place: Place, ws: WebSocket) {
    let no = NEXT.fetch_add(1, Ordering::Relaxed);
    let (mut out, mut from) = ws.split();
    let (tx, mut rx) = tokio::sync::mpsc::channel::<FromServer>(64);
    // A chamber that connects again takes the place of its old connection.
    app.chambers.lock().unwrap().insert(place.id, OnLine { tx: tx.clone(), no });
    let mut beat = tokio::time::interval(Duration::from_secs(10));
    let mut heard = tokio::time::Instant::now();
    let (mut planned, mut last, mut painted) = (None, None, None);
    loop {
        tokio::select! {
            m = rx.recv() => { let Some(m) = m else { break }; if out.send(Message::text(serde_json::to_string(&m).unwrap_or_default())).await.is_err() { break } }
            _ = beat.tick() => {
                if heard.elapsed() > Duration::from_secs(35) || app.chambers.lock().unwrap().get(&place.id).is_none_or(|c| c.no != no) { break }
                let _ = tx.try_send(FromServer::Viewers { count: watching(&app, &place) });
                // Looked up each time, and told when it is another: nothing that changes it has to think of the chamber.
                match crate::timetable::next(&app, &place) {
                    Ok(plans) => if planned.as_ref() != Some(&plans) && tx.try_send(FromServer::Plans { plans: plans.clone() }).is_ok() { planned = Some(plans) },
                    Err(e) => eprintln!("svale-relay: {}: {e}", place.slug),
                }
                match app.db.place(&place.slug) {
                    Ok(p) => { let colour = p.and_then(|p| p.look.banner()); if painted.as_ref() != Some(&colour) && tx.try_send(FromServer::Colour { colour: colour.clone() }).is_ok() { painted = Some(colour) } }
                    Err(e) => eprintln!("svale-relay: {}: {e}", place.slug),
                }
                match after(&app, &place) {
                    Ok(now) => if last != now && now.clone().is_none_or(|a| tx.try_send(FromServer::After(a)).is_ok()) { last = now },
                    Err(e) => eprintln!("svale-relay: {}: {e}", place.slug),
                }
                if out.send(Message::Ping(Bytes::new())).await.is_err() { break }
            }
            m = from.next() => {
                let Some(Ok(m)) = m else { break };
                heard = tokio::time::Instant::now();
                let Message::Text(t) = m else { continue };
                match serde_json::from_str(&t) {
                    Ok(m) => if let Err(e) = said(&app, &place, &tx, m) { eprintln!("svale-relay: {}: {e}", place.slug) },
                    Err(e) => eprintln!("svale-relay: {} said something that can't be read: {e}", place.slug),
                }
            }
        }
    }
    let mut c = app.chambers.lock().unwrap();
    if c.get(&place.id).is_some_and(|c| c.no == no) { c.remove(&place.id); }
}

/// What has become of the chamber's last meeting.
fn after(app: &Shared, place: &Place) -> rusqlite::Result<Option<After>> {
    Ok(app.db.last_held(place.id)?.map(|m| After { meeting: m.id.strip_prefix(&format!("{}-", place.slug)).unwrap_or(&m.id).into(), made: m.video().is_some(), out: m.shown().is_some(),
        checked: m.captions_ok_at.is_some(), days: crate::clerk::days_left(&m), withdrawn: m.withdrawn, id: m.id }))
}

fn said(app: &Shared, place: &Place, tx: &tokio::sync::mpsc::Sender<FromServer>, m: FromChamber) -> rusqlite::Result<()> {
    match m {
        FromChamber::Meeting(m) if app.db.dropped(place, &m)? => {
            stop_sending(app, &format!("{}-{}", place.slug, m.id));
            let _ = tx.try_send(FromServer::Have { meeting: m.id, lines: 0, files: vec![] });
        }
        FromChamber::Meeting(m) => {
            let id = app.db.take(place, &m)?;
            let lines = app.db.line_count(&id)?;
            let _ = tx.try_send(FromServer::Have { meeting: m.id.clone(), lines, files: app.db.files(&id)? });
            if m.state != Some(S::Active) { app.saying.lock().unwrap().remove(&id); }
            if m.state == Some(S::Ended) { stop_sending(app, &id) }
            else if let Some((port, passphrase)) = sending(app, &id, m.began) { let _ = tx.try_send(FromServer::Stream { meeting: m.id, port, passphrase }); }
        }
        FromChamber::Lines { meeting, from, lines } => {
            let id = format!("{}-{meeting}", place.slug);
            let lines = app.db.add_lines(place.id, &id, from, &lines)?;
            app.saying.lock().unwrap().remove(&id);
            let _ = tx.try_send(FromServer::Have { meeting, lines, files: app.db.files(&id)? });
        }
        FromChamber::Saying { meeting, line } => { app.saying.lock().unwrap().insert(format!("{}-{meeting}", place.slug), line); }
        FromChamber::Answer { id, .. } => { if let Some(t) = app.asked.lock().unwrap().remove(&id) { let _ = t.send(m); } }
    }
    Ok(())
}

/// Where this meeting's picture goes: a port of its own while it lasts, and a
/// passphrase that is new each time.
fn sending(app: &Shared, id: &str, began: u64) -> Option<(u16, String)> {
    let mut all = app.live.lock().unwrap();
    if let Some(s) = all.get(id) { return Some((s.port, s.passphrase.clone())) }
    // One meeting at a time for a chamber: an older one that never ended gives up its port.
    let place = |id: &str| id.split('-').next().map(String::from);
    all.retain(|other, s| {
        let older = place(other) == place(id);
        if older { release(app, s) }
        !older
    });
    let Some(port) = app.ports.lock().unwrap().pop_first() else { eprintln!("svale-relay: no media port is free for {id}"); return None };
    let (live, passphrase) = (Live::new(format!("{:x}", crate::db::now()), began), secret());
    tokio::spawn(Arc::clone(&live).receive(app.packager.clone(), port, passphrase.clone()));
    all.insert(id.into(), Sending { live, port, passphrase: passphrase.clone() });
    Some((port, passphrase))
}
fn watching(app: &Shared, place: &Place) -> usize {
    let prefix = format!("{}-", place.slug);
    app.viewers.lock().unwrap().iter_mut().filter(|(id, _)| id.starts_with(&prefix)).map(|(_, w)| w.count()).sum()
}
fn release(app: &Shared, s: &Sending) { s.live.stop(); app.ports.lock().unwrap().insert(s.port); }
fn stop_sending(app: &Shared, id: &str) {
    if let Some(s) = app.live.lock().unwrap().remove(id) { release(app, &s) }
    app.saying.lock().unwrap().remove(id);
    app.viewers.lock().unwrap().remove(id);
}

// ---- files ----

#[derive(Deserialize)]
pub struct Piece { from: u64, size: u64, sha: String }

fn place_for(app: &Shared, p: &Place, meeting: &str, file: &str) -> Result<(String, std::path::PathBuf), Refuse> {
    let plain = |s: &str| !s.is_empty() && s.len() < 100 && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-');
    let id = format!("{}-{meeting}", p.slug);
    if !plain(meeting) || !file.strip_suffix(".mp4").is_some_and(plain) || app.db.meeting(&id)?.is_none() { return Err(Refuse(StatusCode::NOT_FOUND, "There is no such meeting or file.".into())) }
    let dir = app.data.join("meetings").join(&id);
    std::fs::create_dir_all(&dir)?;
    Ok((id, dir.join(file)))
}

/// How much of a file is here.
pub async fn have(State(app): State<Shared>, h: HeaderMap, Path((meeting, file)): Path<(String, String)>) -> Result<Json<Value>, Refuse> {
    let (id, path) = place_for(&app, &chamber(&app, &h)?, &meeting, &file)?;
    if app.db.files(&id)?.contains(&file) { return Ok(Json(json!({"whole": true}))) }
    Ok(Json(json!({"whole": false, "have": std::fs::metadata(path.with_extension("part")).map_or(0, |m| m.len())})))
}

/// A piece of a file, from where the last one ended.  The file counts only
/// once all of it is here and is, by its checksum, the one that was sent.
pub async fn upload(State(app): State<Shared>, h: HeaderMap, Path((meeting, file)): Path<(String, String)>, Query(q): Query<Piece>, body: Bytes) -> Result<Json<Value>, Refuse> {
    let (id, path) = place_for(&app, &chamber(&app, &h)?, &meeting, &file)?;
    let app2 = app.clone();
    tokio::task::spawn_blocking(move || -> Result<Json<Value>, Refuse> {
        if app2.db.files(&id)?.contains(&file) { return Ok(Json(json!({"whole": true}))) }
        let part = path.with_extension("part");
        let mut f = std::fs::OpenOptions::new().create(true).truncate(false).read(true).write(true).open(&part)?;
        let have = f.metadata()?.len();
        if q.from != have { return Ok(Json(json!({"whole": false, "have": have}))) }
        f.seek(SeekFrom::End(0))?;
        f.write_all(&body)?;
        f.sync_data()?;
        let have = have + body.len() as u64;
        if have < q.size { return Ok(Json(json!({"whole": false, "have": have}))) }
        let (mut sum, mut buf) = (Sha256::new(), vec![0; 1 << 20]);
        f.seek(SeekFrom::Start(0))?;
        loop { let n = f.read(&mut buf)?; if n == 0 { break } sum.update(&buf[..n]) }
        if have > q.size || hex(&sum.finalize()) != q.sha {
            std::fs::remove_file(&part)?;
            return Err(Refuse(StatusCode::CONFLICT, "The file did not come through whole. Send it again.".into()));
        }
        std::fs::rename(&part, &path)?;
        if let Some(d) = path.parent() { std::fs::File::open(d)?.sync_all()?; }
        app2.db.has_file(&id, &file, q.size, &q.sha)?;
        Ok(Json(json!({"whole": true})))
    }).await.map_err(|_| Refuse(StatusCode::INTERNAL_SERVER_ERROR, "Something went wrong here.".into()))?
}

// ---- what others ask ----

async fn ask(app: &Shared, h: &HeaderMap, id: &str, what: Value) -> Result<Json<Value>, Refuse> {
    let place = may(app, h, "room")?;
    let m = app.db.meeting(id)?.filter(|m| m.place == place.id).ok_or(Refuse(StatusCode::NOT_FOUND, "There is no such meeting.".into()))?;
    if m.state == "ended" { return Err(Refuse(StatusCode::CONFLICT, "The meeting has ended.".into())) }
    let away = || Refuse(StatusCode::SERVICE_UNAVAILABLE, "The room is not connected.".into());
    let tx = app.chambers.lock().unwrap().get(&place.id).map(|c| c.tx.clone()).ok_or_else(away)?;
    let no = NEXT.fetch_add(1, Ordering::Relaxed);
    let (done, answer) = tokio::sync::oneshot::channel();
    app.asked.lock().unwrap().insert(no, done);
    let sent = tx.send(FromServer::Ask { id: no, what }).await;
    let got = if sent.is_ok() { tokio::time::timeout(Duration::from_secs(10), answer).await.ok().and_then(Result::ok) } else { None };
    app.asked.lock().unwrap().remove(&no);
    match got {
        Some(FromChamber::Answer { ok: true, offered, item, .. }) => Ok(Json(json!({"ok": true, "waits_for_the_clerk": offered, "item": item}))),
        Some(FromChamber::Answer { error, .. }) => Err(Refuse(StatusCode::CONFLICT, error)),
        _ => Err(away()),
    }
}
pub async fn state(State(app): State<Shared>, h: HeaderMap, Path(id): Path<String>, Json(v): Json<Value>) -> Result<Json<Value>, Refuse> { ask(&app, &h, &id, json!({"cmd": "go", "to": v["state"]})).await }
pub async fn agenda(State(app): State<Shared>, h: HeaderMap, Path(id): Path<String>, Json(v): Json<Value>) -> Result<Json<Value>, Refuse> { ask(&app, &h, &id, json!({"cmd": "agenda", "agenda": v["agenda"]})).await }
/// Which item the meeting is on: `{"to": "next"}`, `"previous"`, a number from 1, or null.
/// With `"from"`, only if it is on that one now.
pub async fn item(State(app): State<Shared>, h: HeaderMap, Path(id): Path<String>, Json(v): Json<Value>) -> Result<Json<Value>, Refuse> {
    let Some(to) = v.get("to") else { return Err(Refuse(StatusCode::BAD_REQUEST, "Say where to: \"next\", \"previous\", or an item's number.".into())) };
    let mut what = json!({"cmd": "item", "to": to});
    if let Some(from) = v.get("from") { what["from"] = from.clone() }
    ask(&app, &h, &id, what).await
}
pub async fn preset(State(app): State<Shared>, h: HeaderMap, Path(id): Path<String>, Json(v): Json<Value>) -> Result<Json<Value>, Refuse> { ask(&app, &h, &id, json!({"cmd": "preset", "camera": v["camera"], "preset": v["preset"]})).await }
