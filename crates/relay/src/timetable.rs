//! The meetings that are to be: made by the organisation, and there for
//! everybody to see, share and have in their own calendar.
use crate::{chamber::{may, Refuse, READ}, db::{now, Place, Plan}, live::iso, public::{gone, kept}, Shared};
use axum::{extract::{Path, State}, http::{header, HeaderMap, StatusCode}, response::{IntoResponse, Redirect, Response}, Json};
use serde::Deserialize;
use serde_json::{json, Value};

/// A meeting is still one that is to be this long after it should have begun.
const LATE_MS: u64 = 6 * 3600 * 1000;
/// The clerk sees those that were, for as long as this.
const PAST_MS: u64 = 30 * 24 * 3600 * 1000;
/// The year 2100.
const LAST_MS: u64 = 4_102_444_800_000;

fn told(p: &Plan) -> Value { json!({"id": p.id, "title": p.title, "at": p.at, "room": p.room, "agenda": p.agenda, "cancelled": p.cancelled, "meeting": p.meeting}) }
/// How many of the next meetings a chamber is told of.
const NEXT: usize = 8;
/// What the clerk in the chamber can choose from.
pub fn next(app: &Shared, p: &Place) -> rusqlite::Result<Vec<svale_core::link::Plan>> {
    let all = app.db.plans(p.id, now().saturating_sub(LATE_MS))?;
    Ok(all.into_iter().filter(|p| p.meeting.is_none() && !p.cancelled).take(NEXT).map(|p| svale_core::link::Plan { id: p.id, title: p.title, at: p.at, room: p.room, agenda: p.agenda, words: p.words }).collect())
}
/// Those that have not begun.
fn coming(app: &Shared, p: &Place) -> Result<Vec<Plan>, Refuse> { Ok(app.db.plans(p.id, now().saturating_sub(LATE_MS))?.into_iter().filter(|p| p.meeting.is_none()).collect()) }

pub async fn public(State(app): State<Shared>, Path(slug): Path<String>) -> Result<Response, Refuse> {
    let p = app.db.place(&slug)?.ok_or_else(gone)?;
    Ok(kept(Json(json!({"plans": coming(&app, &p)?.iter().map(told).collect::<Vec<_>>()})), "public, max-age=5", "application/json"))
}
/// The link people share: to the timetable before the meeting, and to the meeting from when it starts.
pub async fn link(State(app): State<Shared>, Path(id): Path<i64>) -> Result<Response, Refuse> {
    let p = app.db.plan(id)?.ok_or_else(gone)?;
    if let Some(m) = p.meeting.as_deref().map(|m| app.db.meeting(m)).transpose()?.flatten().filter(|m| !m.withdrawn) { return Ok(to(&format!("/m/{}", m.id))) }
    let slug = app.db.places()?.into_iter().find(|x| x.id == p.place).ok_or_else(gone)?.slug;
    Ok(to(&format!("/{slug}?plan={id}")))
}
fn to(path: &str) -> Response { ([(header::CACHE_CONTROL, "public, max-age=5")], Redirect::temporary(path)).into_response() }

// ---- calendars ----

pub async fn calendar(State(app): State<Shared>, h: HeaderMap, Path(slug): Path<String>) -> Result<Response, Refuse> {
    let p = app.db.place(&slug)?.ok_or_else(gone)?;
    // Those that were stay a while: a calendar takes away what is no longer there.
    Ok(ics(&p, &app.db.plans(p.id, now().saturating_sub(PAST_MS))?, &site(&h)))
}
pub async fn one(State(app): State<Shared>, h: HeaderMap, Path((slug, id)): Path<(String, i64)>) -> Result<Response, Refuse> {
    let p = app.db.place(&slug)?.ok_or_else(gone)?;
    let plan = app.db.plan(id)?.filter(|x| x.place == p.id).ok_or_else(gone)?;
    Ok(ics(&p, &[plan], &site(&h)))
}
/// Where the server is, as the one who asks sees it.
fn site(h: &HeaderMap) -> String {
    let get = |n: &str| h.get(n).and_then(|v| v.to_str().ok());
    let host = get("host").filter(|s| s.bytes().all(|b| b.is_ascii_alphanumeric() || b".-:[]".contains(&b))).unwrap_or("localhost");
    format!("{}://{host}", if get("x-forwarded-proto") == Some("https") { "https" } else { "http" })
}
fn ics(p: &Place, all: &[Plan], site: &str) -> Response {
    ([(header::CACHE_CONTROL, "public, max-age=300"), (header::CONTENT_TYPE, "text/calendar; charset=utf-8"), (header::CONTENT_DISPOSITION, "inline; filename=\"moter.ics\"")], text(p, all, site)).into_response()
}
fn text(p: &Place, all: &[Plan], site: &str) -> String {
    let mut out = String::new();
    let mut line = |name: &str, v: &str| fold(&mut out, &format!("{name}:{v}"));
    let time = |ms: u64| iso(ms).chars().filter(|c| c.is_ascii_digit() || *c == 'T').take(15).collect::<String>() + "Z";
    for (n, v) in [("BEGIN", "VCALENDAR"), ("VERSION", "2.0"), ("PRODID", "-//Svale//NO"), ("METHOD", "PUBLISH")] { line(n, v) }
    line("X-WR-CALNAME", &plain(&format!("Møter i {}", p.name)));
    for x in all {
        line("BEGIN", "VEVENT");
        line("UID", &format!("{}-{}@svale", p.slug, x.id));
        line("DTSTAMP", &time(x.changed_at));
        line("SEQUENCE", &x.changes.to_string());
        line("DTSTART", &time(x.at));
        line("SUMMARY", &plain(&format!("{}{}, {}", if x.cancelled { "Avlyst: " } else { "" }, x.title, p.name)));
        if !x.room.is_empty() { line("LOCATION", &plain(&x.room)) }
        let link = format!("{site}/p/{}", x.id);
        line("DESCRIPTION", &plain(&x.agenda.iter().enumerate().map(|(n, i)| format!("{}. {i}", n + 1)).chain([link.clone()]).collect::<Vec<_>>().join("\n")));
        line("URL", &link);
        line("STATUS", if x.cancelled { "CANCELLED" } else { "CONFIRMED" });
        line("END", "VEVENT");
    }
    line("END", "VCALENDAR");
    out
}
fn plain(s: &str) -> String { s.replace('\\', "\\\\").replace(';', "\\;").replace(',', "\\,").replace('\n', "\\n") }
/// No line of a calendar is longer than 75 bytes; the rest goes on the next, after a space.
fn fold(out: &mut String, line: &str) {
    let mut n = 0;
    for c in line.chars() {
        if n + c.len_utf8() > 75 { out.push_str("\r\n "); n = 1 }
        out.push(c); n += c.len_utf8();
    }
    out.push_str("\r\n");
}

// ---- the organisation ----

pub async fn all(State(app): State<Shared>, h: HeaderMap) -> Result<Json<Value>, Refuse> {
    let p = may(&app, &h, READ)?;
    Ok(Json(json!({"plans": app.db.plans(p.id, now().saturating_sub(LATE_MS))?.iter().map(whole).collect::<Vec<_>>()})))
}
/// With the words as well, which are the clerk's.
fn whole(p: &Plan) -> Value { let mut v = told(p); v["words"] = json!(p.words); v }
#[derive(Deserialize)]
pub struct New { title: String, at: u64, #[serde(default)] room: String, #[serde(default)] agenda: Vec<String>, #[serde(default)] words: Vec<String>, #[serde(default)] cancelled: bool }
fn save(app: &Shared, h: &HeaderMap, id: i64, n: New) -> Result<Json<Value>, Refuse> {
    let place = may(app, h, "timetable")?.id;
    let tidy = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ");
    let agenda: Vec<String> = n.agenda.iter().map(|i| tidy(i)).filter(|i| !i.is_empty()).collect();
    let words: Vec<String> = n.words.iter().flat_map(|w| svale_core::hearing::list(w)).collect();
    if let Some(why) = svale_core::hearing::wrong(&words) { return Err(Refuse(StatusCode::BAD_REQUEST, why)) }
    let p = Plan { id, place, title: tidy(&n.title), at: n.at, room: tidy(&n.room), agenda, words, cancelled: n.cancelled, changes: 0, changed_at: 0, meeting: None };
    if p.title.is_empty() || p.title.len() > 300 || p.room.len() > 300 || p.agenda.len() > 500 || p.agenda.iter().any(|i| i.len() > 1000) || p.at > LAST_MS { return Err(Refuse(StatusCode::BAD_REQUEST, "A planned meeting needs a name and a time.".into())) }
    let id = app.db.set_plan(&p)?.ok_or(Refuse(StatusCode::NOT_FOUND, "There is no such meeting in the timetable.".into()))?;
    Ok(Json(whole(&Plan { id, ..p })))
}
pub async fn add(State(app): State<Shared>, h: HeaderMap, Json(n): Json<New>) -> Result<Json<Value>, Refuse> { save(&app, &h, 0, n) }
pub async fn change(State(app): State<Shared>, h: HeaderMap, Path(id): Path<i64>, Json(n): Json<New>) -> Result<Json<Value>, Refuse> {
    if id < 1 { return Err(gone()) }
    save(&app, &h, id, n)
}
pub async fn remove(State(app): State<Shared>, h: HeaderMap, Path(id): Path<i64>) -> Result<Json<Value>, Refuse> {
    let p = may(&app, &h, "timetable")?;
    if !app.db.drop_plan(p.id, id)? { return Err(gone()) }
    Ok(Json(json!({"ok": true})))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_calendar_others_can_read() {
        let p = Place { id: 1, slug: "svaledal".into(), name: "Svaledal kommune".into(), keep_days: None, archive: true, look: Default::default() };
        let x = Plan { id: 3, place: 1, title: "Møte; budsjett, del 1".into(), at: 1_798_131_600_000, room: "Salen\r\nBEGIN:VEVENT".split_whitespace().collect::<Vec<_>>().join(" "), agenda: vec!["Å".repeat(90)], words: vec![], cancelled: true, changes: 2, changed_at: 0, meeting: None };
        let s = text(&p, &[x], "https://a.no");
        assert!(s.lines().all(|l| l.len() <= 75) && s.ends_with("END:VCALENDAR\r\n") && s.matches("\r\nBEGIN:VEVENT\r\n").count() == 1, "{s}");
        for part in ["DTSTART:20261224T170000Z\r\n", "SUMMARY:Avlyst: Møte\\; budsjett\\, del 1\\, Svaledal kommune", "SEQUENCE:2\r\n", "STATUS:CANCELLED\r\n", "URL:https://a.no/p/3\r\n"] { assert!(s.replace("\r\n ", "").contains(part), "{part} is not in {s}") }
    }
}
