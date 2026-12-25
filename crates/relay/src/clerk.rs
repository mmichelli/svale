//! What the municipality does with its meetings, with its admin key.
use crate::{archive, chamber::{may, Refuse, CAN, READ}, db::{now, Place, Row, Used}, hooks, Shared};
use axum::{extract::{Path, Query, State}, http::{HeaderMap, StatusCode}, Json};
use serde::Deserialize;
use serde_json::{json, Value};
use svale_core::link::Item;

type Answer = Result<Json<Value>, Refuse>;
/// Captions have to be right this long after the recording is put out.
const CAPTIONS_MS: u64 = 14 * 24 * 3600 * 1000;
/// No meeting is longer.
const WEEK_MS: u64 = 7 * 24 * 3600 * 1000;

fn mine(app: &Shared, h: &HeaderMap, id: &str, what: &str) -> Result<(Place, Row), Refuse> {
    let p = may(app, h, what)?;
    let m = app.db.meeting(id)?.filter(|m| m.place == p.id).ok_or(Refuse(StatusCode::NOT_FOUND, "There is no such meeting.".into()))?;
    Ok((p, m))
}
fn no(why: &str) -> Refuse { Refuse(StatusCode::CONFLICT, why.into()) }
fn bad(why: &str) -> Refuse { Refuse(StatusCode::BAD_REQUEST, why.into()) }

/// How many days there are left to check the captions of a meeting that is over.
pub fn days_left(m: &Row) -> Option<i64> { m.ended_at.filter(|_| m.captions_ok_at.is_none() && !m.withdrawn).map(|e| ((e + CAPTIONS_MS) as i64 - now() as i64).div_euclid(24 * 3600 * 1000) + 1) }
fn about(m: &Row) -> Value {
    // Rounded up: on the last day there is one day left, not none.
    let left = days_left(m);
    json!({"id": m.id, "title": m.title, "began": m.began, "state": m.state, "agenda": m.agenda, "item": m.item, "video": m.video().is_some(), "making_video": m.state == "ended" && !m.withdrawn && m.video().is_none(),
        "waiting_for_recordings": m.open || m.files.is_empty(), "captions_approved_at": m.captions_ok_at, "days_left_for_captions": left, "withdrawn": m.withdrawn, "cuts": m.cuts})
}

pub async fn all(State(app): State<Shared>, h: HeaderMap) -> Answer {
    let p = may(&app, &h, READ)?;
    Ok(Json(json!({"municipality": p.name, "slug": p.slug, "keep_days": p.keep_days, "archive": p.archive, "look": p.look, "logo": crate::look::logo_at(&app, &p), "chamber_connected": app.chambers.lock().unwrap().contains_key(&p.id),
        "meetings": app.db.meetings(Some(p.id))?.iter().map(|m| { let mut v = about(m); v["tips"] = app.db.tip_count(&m.id)?.into(); Ok(v) }).collect::<Result<Vec<_>, Refuse>>()?})))
}
pub async fn one(State(app): State<Shared>, h: HeaderMap, Path(id): Path<String>) -> Answer {
    let (_, m) = mine(&app, &h, &id, READ)?;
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
    mine(&app, &h, &id, "captions")?;
    let tidy = |s: Option<String>| s.map(|s| s.split_whitespace().collect::<Vec<_>>().join(" "));
    if c.text.as_ref().is_some_and(|t| t.len() > 5000) || c.speaker.as_ref().is_some_and(|t| t.len() > 200) { return Err(bad("That is too long for one caption.")) }
    if !app.db.correct(&id, i, tidy(c.text).as_deref(), tidy(c.speaker).as_deref())? { return Err(Refuse(StatusCode::NOT_FOUND, "There is no such line.".into())) }
    Ok(Json(json!({"ok": true})))
}
/// The line as the clerk saw it.
#[derive(Deserialize)]
pub struct Saw { speaker: String, text: String }
pub async fn use_tip(State(app): State<Shared>, h: HeaderMap, Path((id, tip)): Path<(String, i64)>, Json(saw): Json<Saw>) -> Answer {
    mine(&app, &h, &id, "captions")?;
    match app.db.use_tip(&id, tip, (&saw.speaker, &saw.text))? {
        Used::Yes => Ok(Json(json!({"ok": true}))),
        Used::Gone => Err(Refuse(StatusCode::NOT_FOUND, "Somebody has dealt with that suggestion.".into())),
        Used::Changed => Err(no("Somebody else has changed the line. Load the page again.")),
    }
}
pub async fn drop_tip(State(app): State<Shared>, h: HeaderMap, Path((id, tip)): Path<(String, i64)>) -> Answer {
    mine(&app, &h, &id, "captions")?;
    app.db.drop_tip(&id, tip)?;
    Ok(Json(json!({"ok": true})))
}
#[derive(Deserialize)]
pub struct Agenda { was: Vec<Item>, agenda: Vec<Item> }
/// The agenda after the meeting: a time that was missed, a title put right.
/// During the meeting it is the chamber's.
pub async fn agenda(State(app): State<Shared>, h: HeaderMap, Path(id): Path<String>, Json(mut a): Json<Agenda>) -> Answer {
    let (p, m) = mine(&app, &h, &id, "captions")?;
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
    mine(&app, &h, &id, "captions")?;
    let (from, to) = (r.from.trim(), r.to.split_whitespace().collect::<Vec<_>>().join(" "));
    if from.is_empty() || from.len() > 200 || to.len() > 200 || !r.look && to.is_empty() { return Err(bad("Write what is to be changed, and what it is to be.")) }
    Ok(Json(json!({"lines": app.db.replace(&id, from, &to, r.look)?})))
}
pub async fn approve_captions(State(app): State<Shared>, h: HeaderMap, Path(id): Path<String>) -> Answer {
    let (p, m) = mine(&app, &h, &id, "publish")?;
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
    let (_, m) = mine(app, h, id, "publish")?;
    if m.state != "ended" { return Err(no("A passage can be taken out when the meeting is over.")) }
    if c.to_ms <= c.from_ms || c.to_ms > WEEK_MS { return Err(bad("The passage has to end after it begins.")) }
    if !app.db.cut(id, (c.from_ms, c.to_ms), out)? { return Err(no(if out { "That passage is out already." } else { "That passage was not taken out." })) }
    Ok(Json(json!({"ok": true})))
}
pub async fn withdraw(State(app): State<Shared>, h: HeaderMap, Path(id): Path<String>) -> Answer {
    let (p, m) = mine(&app, &h, &id, "publish")?;
    if m.state != "ended" { return Err(no("The meeting is not over yet.")) }
    if !m.withdrawn { app.db.withdraw(p.id, &id)? }
    Ok(Json(json!({"ok": true})))
}

/// What is kept, what the public gets, and which systems are told.
fn told(app: &Shared, p: &Place) -> Answer {
    Ok(Json(json!({"municipality": p.name, "slug": p.slug, "keep_days": p.keep_days, "archive": p.archive,
        "webhooks": app.db.hooks(Some(p.id))?.iter().map(|h| json!({"id": h.id, "url": h.url, "events": h.kinds, "waiting": h.waiting, "wrong": h.wrong})).collect::<Vec<_>>()})))
}
pub async fn settings(State(app): State<Shared>, h: HeaderMap) -> Answer { let p = may(&app, &h, READ)?; told(&app, &p) }
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settings { #[serde(default, deserialize_with = "given")] keep_days: Option<Option<i64>>, archive: Option<bool> }
/// Null is an answer, and not the same as nothing said.
fn given<'a, D: serde::Deserializer<'a>>(d: D) -> Result<Option<Option<i64>>, D::Error> { Option::deserialize(d).map(Some) }
pub async fn set_settings(State(app): State<Shared>, h: HeaderMap, Json(s): Json<Settings>) -> Answer {
    let p = may(&app, &h, "settings")?;
    if let Some(days) = s.keep_days {
        if days.is_some_and(|d| !(1..=36_500).contains(&d)) { return Err(bad("keep_days is a number of days, or null to keep for good.")) }
        app.db.keep_days(p.id, days)?;
    }
    if let Some(on) = s.archive { app.db.archive(p.id, on)? }
    let p = may(&app, &h, READ)?;
    told(&app, &p)
}

/// Everything others can be told of.
pub const KINDS: &[(&str, &str)] = &[("meeting.started", "a meeting began"), ("meeting.paused", "it went into recess or closed session"), ("meeting.resumed", "it went on"), ("meeting.ended", "it is over"), ("meeting.archived", "its video is ready"), ("meeting.withdrawn", "it was taken away from the public"),
    ("agenda.item", "the meeting moved to an item"), ("agenda.changed", "the agenda was changed after the meeting"), ("transcript.segment", "somebody said something"), ("captions.approved", "the captions were approved"), ("suggestion.received", "somebody suggests a change to the text"), ("timetable.changed", "a planned meeting was added, changed, cancelled or removed")];
fn kinds(asked: Vec<String>) -> Result<Vec<String>, Refuse> {
    if asked.is_empty() { return Ok(vec!["*".into()]) }
    for k in &asked {
        let whole = k.strip_suffix(".*").map_or_else(|| k == "*" || KINDS.iter().any(|(n, _)| n == k), |group| KINDS.iter().any(|(n, _)| n.split('.').next() == Some(group)));
        if !whole { return Err(bad(&format!("There is no event \"{}\". There are: {}. \"meeting.*\" is all that begin so.", k.chars().take(60).collect::<String>(), KINDS.iter().map(|k| k.0).collect::<Vec<_>>().join(", ")))) }
    }
    Ok(asked)
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewHook { url: String, #[serde(default)] events: Vec<String> }
pub async fn add_hook(State(app): State<Shared>, h: HeaderMap, Json(n): Json<NewHook>) -> Answer {
    let p = may(&app, &h, "settings")?;
    hooks::allowed(&n.url, app.inside).map_err(|e| bad(&e))?;
    let kinds = kinds(n.events)?;
    if app.db.hooks(Some(p.id))?.len() >= 20 { return Err(no("There are 20 already. Remove one first.")) }
    let (id, secret) = app.db.add_hook(&p, &n.url, &kinds)?;
    // The secret is shown this once.
    Ok(Json(json!({"id": id, "secret": secret, "events": kinds})))
}
pub async fn drop_hook(State(app): State<Shared>, h: HeaderMap, Path(id): Path<i64>) -> Answer {
    let p = may(&app, &h, "settings")?;
    if app.db.drop_hook(p.id, id)? { Ok(Json(json!({"ok": true}))) } else { Err(Refuse(StatusCode::NOT_FOUND, "There is no such webhook.".into())) }
}
#[derive(Deserialize)]
pub struct After { after: Option<i64>, #[serde(default)] events: String, limit: Option<i64> }
/// For a system that asks now and then, because nothing on the internet can reach it.
pub async fn events(State(app): State<Shared>, h: HeaderMap, Query(q): Query<After>) -> Answer {
    let p = may(&app, &h, READ)?;
    let kinds = kinds(q.events.split(',').map(str::trim).filter(|k| !k.is_empty()).map(String::from).collect())?;
    // The first time there is nothing to go on from: from now on.
    let Some(after) = q.after else { return Ok(Json(json!({"events": [], "last": app.db.last_event()?, "more": false}))) };
    let most = q.limit.unwrap_or(100).clamp(1, 1000);
    let all = app.db.events(p.id, after, &kinds, most)?;
    let list = all.iter().map(|e| serde_json::from_str(&e.text())).collect::<Result<Vec<Value>, _>>().map_err(|_| no("An event can't be read."))?;
    Ok(Json(json!({"events": list, "last": all.last().map_or(after, |e| e.id), "more": all.len() as i64 == most})))
}

pub async fn keys(State(app): State<Shared>, h: HeaderMap) -> Answer {
    let p = may(&app, &h, "*")?;
    Ok(Json(json!({"keys": app.db.keys(p.id)?.iter().map(|k| json!({"id": k.id, "name": k.name, "can": k.can, "made_at": k.made_at, "used_at": k.used_at})).collect::<Vec<_>>()})))
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewKey { name: String, #[serde(default)] can: Vec<String> }
pub async fn add_key(State(app): State<Shared>, h: HeaderMap, Json(k): Json<NewKey>) -> Answer {
    let p = may(&app, &h, "*")?;
    let name = k.name.trim();
    if name.is_empty() || name.len() > 100 { return Err(bad("Give the key a name, such as the system that is to have it.")) }
    if let Some(c) = k.can.iter().find(|c| !CAN.iter().any(|(n, _)| n == c)) { return Err(bad(&format!("A key can't be given \"{}\". It can be given: {}. Every key may read.", c.chars().take(60).collect::<String>(), CAN.iter().map(|c| c.0).collect::<Vec<_>>().join(", ")))) }
    if app.db.keys(p.id)?.len() >= 50 { return Err(no("There are 50 already. Remove one first.")) }
    let (id, key) = app.db.add_key(p.id, name, &k.can)?;
    Ok(Json(json!({"id": id, "key": key, "can": k.can})))
}
pub async fn drop_key(State(app): State<Shared>, h: HeaderMap, Path(id): Path<i64>) -> Answer {
    let p = may(&app, &h, "*")?;
    if app.db.drop_key(p.id, id)? { Ok(Json(json!({"ok": true}))) } else { Err(Refuse(StatusCode::NOT_FOUND, "There is no such key.".into())) }
}
