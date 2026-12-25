//! What the municipality does with its meetings, with its admin key.
use crate::{archive, chamber::{admin, Refuse}, db::{now, secret, Place, Row, Used}, hooks, Shared};
use axum::{extract::{Path, State}, http::{HeaderMap, StatusCode}, Json};
use serde::Deserialize;
use serde_json::{json, Value};
use svale_core::link::Item;

type Answer = Result<Json<Value>, Refuse>;
/// Captions have to be right this long after the recording is put out.
const CAPTIONS_MS: u64 = 14 * 24 * 3600 * 1000;
/// No meeting is longer.
const WEEK_MS: u64 = 7 * 24 * 3600 * 1000;

fn mine(app: &Shared, h: &HeaderMap, id: &str) -> Result<(Place, Row), Refuse> {
    let p = admin(app, h)?;
    let m = app.db.meeting(id)?.filter(|m| m.place == p.id).ok_or(Refuse(StatusCode::NOT_FOUND, "There is no such meeting.".into()))?;
    Ok((p, m))
}
fn no(why: &str) -> Refuse { Refuse(StatusCode::CONFLICT, why.into()) }
fn bad(why: &str) -> Refuse { Refuse(StatusCode::BAD_REQUEST, why.into()) }

fn about(m: &Row) -> Value {
    // Rounded up: on the last day there is one day left, not none.
    let left = m.ended_at.filter(|_| m.captions_ok_at.is_none() && !m.withdrawn).map(|e| ((e + CAPTIONS_MS) as i64 - now() as i64).div_euclid(24 * 3600 * 1000) + 1);
    json!({"id": m.id, "title": m.title, "began": m.began, "state": m.state, "agenda": m.agenda, "item": m.item, "video": m.video().is_some(), "making_video": m.state == "ended" && !m.withdrawn && m.video().is_none(),
        "waiting_for_recordings": m.open || m.files.is_empty(), "captions_approved_at": m.captions_ok_at, "days_left_for_captions": left, "withdrawn": m.withdrawn, "cuts": m.cuts})
}

pub async fn all(State(app): State<Shared>, h: HeaderMap) -> Answer {
    let p = admin(&app, &h)?;
    Ok(Json(json!({"municipality": p.name, "slug": p.slug, "keep_days": p.keep_days, "archive": p.archive, "webhook": p.hook_url, "webhooks_waiting": app.db.events_waiting(p.id)?, "chamber_connected": app.chambers.lock().unwrap().contains_key(&p.id),
        "meetings": app.db.meetings(Some(p.id))?.iter().map(|m| { let mut v = about(m); v["tips"] = app.db.tip_count(&m.id)?.into(); Ok(v) }).collect::<Result<Vec<_>, Refuse>>()?})))
}
pub async fn one(State(app): State<Shared>, h: HeaderMap, Path(id): Path<String>) -> Answer {
    let (_, m) = mine(&app, &h, &id)?;
    let mut v = about(&m);
    v["lines"] = app.db.lines_to_correct(&id)?.into_iter().map(|(i, l, heard)| json!({"i": i, "start_ms": l.start_ms, "end_ms": l.end_ms, "speaker": l.speaker, "text": l.text, "heard": heard, "video_ms": archive::in_video(&m.spans, l.start_ms), "cut": archive::is_cut(&m.cuts, l.start_ms, l.end_ms)})).collect();
    v["video_at"] = crate::public::for_clerk(&app, &m).into();
    v["tips"] = app.db.tips(&id)?.into_iter().map(|t| json!({"id": t.id, "line": t.line, "speaker": t.speaker, "text": t.text, "at": t.at})).collect();
    v["log"] = app.db.log(&id)?.into_iter().map(|(at, what)| json!({"at": at, "what": what})).collect();
    Ok(Json(v))
}

#[derive(Deserialize)]
pub struct Correction { text: Option<String>, speaker: Option<String> }
pub async fn correct(State(app): State<Shared>, h: HeaderMap, Path((id, i)): Path<(String, i64)>, Json(c): Json<Correction>) -> Answer {
    mine(&app, &h, &id)?;
    let tidy = |s: Option<String>| s.map(|s| s.split_whitespace().collect::<Vec<_>>().join(" "));
    if c.text.as_ref().is_some_and(|t| t.len() > 5000) || c.speaker.as_ref().is_some_and(|t| t.len() > 200) { return Err(bad("That is too long for one caption.")) }
    if !app.db.correct(&id, i, tidy(c.text).as_deref(), tidy(c.speaker).as_deref())? { return Err(Refuse(StatusCode::NOT_FOUND, "There is no such line.".into())) }
    Ok(Json(json!({"ok": true})))
}
/// The line as the clerk saw it.
#[derive(Deserialize)]
pub struct Saw { speaker: String, text: String }
pub async fn use_tip(State(app): State<Shared>, h: HeaderMap, Path((id, tip)): Path<(String, i64)>, Json(saw): Json<Saw>) -> Answer {
    mine(&app, &h, &id)?;
    match app.db.use_tip(&id, tip, (&saw.speaker, &saw.text))? {
        Used::Yes => Ok(Json(json!({"ok": true}))),
        Used::Gone => Err(Refuse(StatusCode::NOT_FOUND, "Somebody has dealt with that suggestion.".into())),
        Used::Changed => Err(no("Somebody else has changed the line. Load the page again.")),
    }
}
pub async fn drop_tip(State(app): State<Shared>, h: HeaderMap, Path((id, tip)): Path<(String, i64)>) -> Answer {
    mine(&app, &h, &id)?;
    app.db.drop_tip(&id, tip)?;
    Ok(Json(json!({"ok": true})))
}
#[derive(Deserialize)]
pub struct Agenda { was: Vec<Item>, agenda: Vec<Item> }
/// The agenda after the meeting: a time that was missed, a title put right.
/// During the meeting it is the chamber's.
pub async fn agenda(State(app): State<Shared>, h: HeaderMap, Path(id): Path<String>, Json(mut a): Json<Agenda>) -> Answer {
    let (p, m) = mine(&app, &h, &id)?;
    if m.state != "ended" { return Err(no("The meeting is not over yet.")) }
    for i in &mut a.agenda { i.title = i.title.split_whitespace().collect::<Vec<_>>().join(" ") }
    if a.agenda.len() > 500 || a.agenda.iter().any(|i| i.title.is_empty() || i.title.len() > 1000 || i.at_ms.is_some_and(|t| t > WEEK_MS)) { return Err(bad("Every item needs a name, and a time within the meeting or none.")) }
    if !app.db.set_agenda(p.id, &id, &a.was, &a.agenda)? { return Err(no("Somebody else has changed the agenda. Load the page again.")) }
    Ok(Json(json!({"agenda": a.agenda})))
}
#[derive(Deserialize)]
pub struct Replace { from: String, to: String, #[serde(default)] look: bool }
/// One word or name for another in the whole meeting.  `look` only says in which lines.
pub async fn replace(State(app): State<Shared>, h: HeaderMap, Path(id): Path<String>, Json(r): Json<Replace>) -> Answer {
    mine(&app, &h, &id)?;
    let (from, to) = (r.from.trim(), r.to.split_whitespace().collect::<Vec<_>>().join(" "));
    if from.is_empty() || from.len() > 200 || to.len() > 200 || !r.look && to.is_empty() { return Err(bad("Write what is to be changed, and what it is to be.")) }
    Ok(Json(json!({"lines": app.db.replace(&id, from, &to, r.look)?})))
}
pub async fn approve_captions(State(app): State<Shared>, h: HeaderMap, Path(id): Path<String>) -> Answer {
    let (p, m) = mine(&app, &h, &id)?;
    if m.state != "ended" { return Err(no("The meeting is not over yet.")) }
    app.db.approve_captions(p.id, &id)?;
    Ok(Json(json!({"ok": true})))
}

#[derive(Deserialize)]
pub struct Passage { from_ms: u64, to_ms: u64 }
/// Take a passage out of everything the public can reach, or put it back.
pub async fn cut(State(app): State<Shared>, h: HeaderMap, Path(id): Path<String>, Json(c): Json<Passage>) -> Answer { change_cuts(&app, &h, &id, c, true) }
pub async fn uncut(State(app): State<Shared>, h: HeaderMap, Path(id): Path<String>, Json(c): Json<Passage>) -> Answer { change_cuts(&app, &h, &id, c, false) }
fn change_cuts(app: &Shared, h: &HeaderMap, id: &str, c: Passage, out: bool) -> Answer {
    let (_, m) = mine(app, h, id)?;
    if m.state != "ended" { return Err(no("A passage can be taken out when the meeting is over.")) }
    if c.to_ms <= c.from_ms || c.to_ms > WEEK_MS { return Err(bad("The passage has to end after it begins.")) }
    if !app.db.cut(id, (c.from_ms, c.to_ms), out)? { return Err(no(if out { "That passage is out already." } else { "That passage was not taken out." })) }
    Ok(Json(json!({"ok": true})))
}
pub async fn withdraw(State(app): State<Shared>, h: HeaderMap, Path(id): Path<String>) -> Answer {
    let (p, m) = mine(&app, &h, &id)?;
    if m.state != "ended" { return Err(no("The meeting is not over yet.")) }
    if !m.withdrawn { app.db.withdraw(p.id, &id)? }
    Ok(Json(json!({"ok": true})))
}

pub async fn settings(State(app): State<Shared>, h: HeaderMap, Json(v): Json<Value>) -> Answer {
    let p = admin(&app, &h)?;
    let mut said = json!({"ok": true});
    if let Some(k) = v.get("keep_days") {
        let days = match k { Value::Null => None, k => Some(k.as_i64().filter(|d| (1..=36_500).contains(d)).ok_or(bad("keep_days is a number of days, or null to keep for good."))?) };
        app.db.keep_days(p.id, days)?;
    }
    if let Some(on) = v.get("archive") { app.db.archive(p.id, on.as_bool().ok_or(bad("archive is true or false."))?)? }
    if let Some(u) = v.get("webhook") {
        match u.as_str().filter(|u| !u.is_empty()) {
            None => app.db.hook(p.id, None)?,
            Some(u) => {
                hooks::allowed(u, app.inside).map_err(|e| bad(&e))?;
                let s = secret();
                app.db.hook(p.id, Some((u, &s)))?;
                hooks::hello(&app, &p)?;
                // Shown this once.
                said["webhook_secret"] = s.into();
            }
        }
    }
    Ok(Json(said))
}
