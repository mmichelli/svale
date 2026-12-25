//! Everything the server remembers, in one SQLite file.
use rusqlite::{params, Connection, OptionalExtension};
use sha2::{Digest, Sha256};
use std::{path::Path, sync::{Mutex, MutexGuard}};
use svale_core::{captions::Segment, link::{Item, Meeting}, meeting::State};

/// One entry for each version of the tables; a new one is added at the end.
const STEPS: &[&str] = &["
CREATE TABLE places(id INTEGER PRIMARY KEY, slug TEXT UNIQUE NOT NULL, name TEXT NOT NULL, chamber_key TEXT UNIQUE NOT NULL, admin_key TEXT UNIQUE NOT NULL,
  keep_days INTEGER, need_yes INTEGER NOT NULL DEFAULT 1, hook_url TEXT, hook_secret TEXT);
CREATE TABLE meetings(n INTEGER PRIMARY KEY, id TEXT UNIQUE NOT NULL, place INTEGER NOT NULL REFERENCES places(id), local TEXT NOT NULL, title TEXT NOT NULL, began INTEGER NOT NULL, state TEXT NOT NULL,
  agenda TEXT NOT NULL DEFAULT '[]', files TEXT NOT NULL DEFAULT '[]', open INTEGER NOT NULL DEFAULT 1, line_count INTEGER NOT NULL DEFAULT 0,
  spans TEXT NOT NULL DEFAULT '[]', master INTEGER NOT NULL DEFAULT 0, ended_at INTEGER, captions_ok_at INTEGER, withdrawn INTEGER NOT NULL DEFAULT 0,
  draft TEXT, draft_no INTEGER NOT NULL DEFAULT 0, approved_no INTEGER NOT NULL DEFAULT 0, out_no INTEGER NOT NULL DEFAULT 0, cuts TEXT NOT NULL DEFAULT '[]', cut_no INTEGER NOT NULL DEFAULT 0, made_no INTEGER NOT NULL DEFAULT -1, UNIQUE(place, local));
CREATE TABLE lines(meeting TEXT NOT NULL REFERENCES meetings(id) ON DELETE CASCADE, i INTEGER NOT NULL, start_ms INTEGER NOT NULL, end_ms INTEGER NOT NULL, speaker TEXT NOT NULL, text TEXT NOT NULL,
  heard TEXT NOT NULL, PRIMARY KEY(meeting, i)) WITHOUT ROWID;
CREATE TABLE files(meeting TEXT NOT NULL REFERENCES meetings(id) ON DELETE CASCADE, file TEXT NOT NULL, size INTEGER NOT NULL, sha TEXT NOT NULL, PRIMARY KEY(meeting, file)) WITHOUT ROWID;
CREATE TABLE events(id INTEGER PRIMARY KEY AUTOINCREMENT, place INTEGER NOT NULL REFERENCES places(id), kind TEXT NOT NULL, body TEXT NOT NULL, at INTEGER NOT NULL, tries INTEGER NOT NULL DEFAULT 0, next_at INTEGER NOT NULL DEFAULT 0);
CREATE INDEX events_of ON events(place, id);
CREATE TABLE log(meeting TEXT NOT NULL REFERENCES meetings(id) ON DELETE CASCADE, at INTEGER NOT NULL, what TEXT NOT NULL);
-- A line's number here is the meeting's n, times a million, and its own.
CREATE VIRTUAL TABLE words USING fts5(text, speaker, tokenize='unicode61 remove_diacritics 0');
", "ALTER TABLE meetings ADD COLUMN item INTEGER;",
// Set once the municipality has changed the agenda itself: the chamber no longer does.
"ALTER TABLE meetings ADD COLUMN agenda_own INTEGER NOT NULL DEFAULT 0;",
// The timetable, and what the public has said is wrong in a transcript.
"CREATE TABLE plans(id INTEGER PRIMARY KEY AUTOINCREMENT, place INTEGER NOT NULL REFERENCES places(id) ON DELETE CASCADE, title TEXT NOT NULL, at INTEGER NOT NULL, room TEXT NOT NULL, agenda TEXT NOT NULL,
  cancelled INTEGER NOT NULL DEFAULT 0, changes INTEGER NOT NULL DEFAULT 0, changed_at INTEGER NOT NULL, meeting TEXT REFERENCES meetings(id) ON DELETE SET NULL);
CREATE INDEX plans_of ON plans(place, at);
CREATE TABLE tips(id INTEGER PRIMARY KEY AUTOINCREMENT, meeting TEXT NOT NULL REFERENCES meetings(id) ON DELETE CASCADE, i INTEGER NOT NULL, speaker TEXT NOT NULL, text TEXT NOT NULL, at INTEGER NOT NULL, UNIQUE(meeting, i, speaker, text));",
// Whether the public gets the recordings once a meeting is over.
"ALTER TABLE places ADD COLUMN archive INTEGER NOT NULL DEFAULT 1;",
// Several systems are told, each of what it wants; what has happened can be asked for as well.  Keys that may do some things only.  How the pages look.
"CREATE TABLE hooks(id INTEGER PRIMARY KEY AUTOINCREMENT, place INTEGER NOT NULL REFERENCES places(id) ON DELETE CASCADE, url TEXT NOT NULL, secret TEXT NOT NULL, kinds TEXT NOT NULL DEFAULT '[\"*\"]', wrong TEXT);
CREATE TABLE deliveries(hook INTEGER NOT NULL REFERENCES hooks(id) ON DELETE CASCADE, event INTEGER NOT NULL REFERENCES events(id) ON DELETE CASCADE, tries INTEGER NOT NULL DEFAULT 0, next_at INTEGER NOT NULL DEFAULT 0, PRIMARY KEY(hook, event)) WITHOUT ROWID;
CREATE INDEX deliveries_of ON deliveries(event);
CREATE INDEX events_at ON events(at);
INSERT INTO hooks(place,url,secret) SELECT id,hook_url,hook_secret FROM places WHERE hook_url IS NOT NULL;
INSERT INTO deliveries(hook,event,tries,next_at) SELECT h.id,e.id,e.tries,e.next_at FROM events e JOIN hooks h ON h.place=e.place;
ALTER TABLE places DROP COLUMN hook_url; ALTER TABLE places DROP COLUMN hook_secret; ALTER TABLE events DROP COLUMN tries; ALTER TABLE events DROP COLUMN next_at;
CREATE TABLE keys(id INTEGER PRIMARY KEY AUTOINCREMENT, place INTEGER NOT NULL REFERENCES places(id) ON DELETE CASCADE, name TEXT NOT NULL, hash TEXT UNIQUE NOT NULL, can TEXT NOT NULL, made_at INTEGER NOT NULL, used_at INTEGER);
ALTER TABLE places ADD COLUMN look TEXT NOT NULL DEFAULT '{}';
CREATE TABLE logos(place INTEGER PRIMARY KEY REFERENCES places(id) ON DELETE CASCADE, kind TEXT NOT NULL, bytes BLOB NOT NULL);
ALTER TABLE plans ADD COLUMN words TEXT NOT NULL DEFAULT '[]';"];

pub struct Db(Mutex<Connection>);
#[derive(Debug, Clone)]
pub struct Place { pub id: i64, pub slug: String, pub name: String, pub keep_days: Option<i64>, pub archive: bool, pub look: crate::look::Look }
#[derive(Debug, Clone)]
pub struct Row { pub id: String, pub place: i64, pub title: String, pub began: u64, pub state: String, pub agenda: Vec<svale_core::link::Item>, pub item: Option<usize>, pub files: Vec<(String, u64)>, pub open: bool,
    /// Where each stretch of the master begins, in the meeting's time and the master's, and how long it is.
    pub spans: Vec<(u64, u64, u64)>, pub master: bool, pub ended_at: Option<u64>, pub captions_ok_at: Option<u64>, pub withdrawn: bool,
    pub draft: Option<serde_json::Value>, pub draft_no: i64, pub approved_no: i64, pub out_no: i64, pub cuts: Vec<(u64, u64)>,
    /// How often the cuts have changed, and which of those the video was made for.
    pub cut_no: i64, pub made_no: i64,
    /// Whether the municipality lets the public have its recordings.
    pub archive: bool }
impl Row {
    /// The number of the video the public may see.
    pub fn shown(&self) -> Option<i64> { self.video().filter(|_| self.archive) }
    /// The number of the video as it should be, if it is made.
    pub fn video(&self) -> Option<i64> { (self.master && !self.withdrawn && self.made_no == self.cut_no && !self.spans.is_empty()).then_some(self.made_no) }
}

pub fn now() -> u64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64) }
pub fn hash(key: &str) -> String { hex(&Sha256::digest(key.as_bytes())) }
pub fn hex(b: &[u8]) -> String { b.iter().map(|b| format!("{b:02x}")).collect() }
pub fn secret() -> String { let mut b = [0u8; 24]; getrandom::fill(&mut b).expect("the system's randomness"); hex(&b) }
pub fn state_name(s: State) -> &'static str { match s { State::Idle => "idle", State::Active => "active", State::Recess => "recess", State::Closed => "closed", State::Ended => "ended" } }
type R<T> = rusqlite::Result<T>;

impl Db {
    pub fn open(path: &Path) -> R<Db> {
        let c = Connection::open(path)?;
        c.execute_batch("PRAGMA journal_mode=WAL; PRAGMA synchronous=FULL; PRAGMA foreign_keys=ON; PRAGMA busy_timeout=5000;")?;
        let at: usize = c.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))? as usize;
        for (i, step) in STEPS.iter().enumerate().skip(at) { c.execute_batch(&format!("BEGIN; {step} PRAGMA user_version={}; COMMIT;", i + 1))?; }
        Ok(Db(Mutex::new(c)))
    }
    pub fn lock(&self) -> MutexGuard<'_, Connection> { self.0.lock().unwrap_or_else(|e| e.into_inner()) }

    /// A new municipality; its two keys are shown once and only their hashes kept.
    pub fn add_place(&self, slug: &str, name: &str) -> R<(String, String)> {
        let (chamber, admin) = (secret(), secret());
        self.lock().execute("INSERT INTO places(slug,name,chamber_key,admin_key) VALUES(?,?,?,?)", params![slug, name, hash(&chamber), hash(&admin)])?;
        Ok((chamber, admin))
    }
    fn place_by(&self, col: &str, v: &str) -> R<Option<Place>> { self.place_where(&format!("{col}=?"), v) }
    fn place_where(&self, which: &str, v: &str) -> R<Option<Place>> {
        self.lock().query_row(&format!("SELECT {PLACE} FROM places WHERE {which}"), [v], place).optional()
    }
    pub fn chamber(&self, key: &str) -> R<Option<Place>> { self.place_by("chamber_key", &hash(key)) }
    /// Whose key it is, and what it may do; the admin key may do everything.
    pub fn key(&self, key: &str) -> R<Option<(Place, Vec<String>)>> {
        let hash = hash(key);
        if let Some(p) = self.place_by("admin_key", &hash)? { return Ok(Some((p, vec!["*".into()]))) }
        let found: Option<(i64, String, i64)> = self.lock().query_row("SELECT id,can,coalesce(used_at,0) FROM keys WHERE hash=?", [&hash], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).optional()?;
        let Some((id, can, used)) = found else { return Ok(None) };
        // To the nearest hour is enough to see which are in use.
        if now() as i64 - used > 3_600_000 { self.lock().execute("UPDATE keys SET used_at=? WHERE id=?", params![now() as i64, id])?; }
        Ok(self.place_where("id=(SELECT place FROM keys WHERE hash=?)", &hash)?.map(|p| (p, serde_json::from_str(&can).unwrap_or_default())))
    }
    pub fn place(&self, slug: &str) -> R<Option<Place>> { self.place_by("slug", slug) }
    pub fn places(&self) -> R<Vec<Place>> { let c = self.lock(); let mut s = c.prepare(&format!("SELECT {PLACE} FROM places ORDER BY name"))?; let r = s.query_map([], place)?.collect(); r }

    pub fn meeting(&self, id: &str) -> R<Option<Row>> { self.lock().query_row(&format!("SELECT {ROW} FROM meetings WHERE id=?"), [id], row).optional() }
    pub fn meetings(&self, place: Option<i64>) -> R<Vec<Row>> {
        let c = self.lock();
        let mut s = c.prepare(&format!("SELECT {ROW} FROM meetings WHERE ?1 IS NULL OR place=?1 ORDER BY began DESC"))?;
        let r = s.query_map([place], row)?.collect(); r
    }

    /// The last one, once it is over.
    pub fn last_held(&self, place: i64) -> R<Option<Row>> {
        self.lock().query_row(&format!("SELECT {ROW} FROM meetings WHERE place=? ORDER BY began DESC LIMIT 1"), [place], row).optional().map(|m| m.filter(|m| m.state == "ended"))
    }

    /// A meeting that was dropped before it began: nothing was sent or recorded, so nobody is told that it ended.
    pub fn dropped(&self, p: &Place, m: &Meeting) -> R<bool> {
        if m.state != Some(State::Ended) || !m.files.is_empty() || m.open || m.lines > 0 { return Ok(false) }
        let (id, c) = (format!("{}-{}", p.slug, m.id), self.lock());
        let state: Option<String> = c.query_row("SELECT state FROM meetings WHERE id=?", [&id], |r| r.get(0)).optional()?;
        if state.is_some_and(|s| s != "idle") { return Ok(false) }
        c.execute("DELETE FROM meetings WHERE id=?", [&id])?;
        Ok(true)
    }

    /// Take over what the chamber says of its meeting, and tell others of a new state.
    pub fn take(&self, p: &Place, m: &Meeting) -> R<String> {
        let id = format!("{}-{}", p.slug, m.id);
        let mut c = self.lock();
        let t = c.transaction()?;
        let old: Option<(String, Option<i64>)> = t.query_row("SELECT state,item FROM meetings WHERE id=?", [&id], |r| Ok((r.get(0)?, r.get(1)?))).optional()?;
        let (was, was_on) = old.unwrap_or_else(|| ("idle".into(), None));
        let on = m.item.map(|n| n as i64);
        // While it changes, the public is shown what was.
        let state = m.state.map_or_else(|| was.clone(), |s| state_name(s).to_string());
        t.execute("INSERT INTO meetings(id,place,local,title,began,state,agenda,files,open,item) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)
            ON CONFLICT(id) DO UPDATE SET title=?4,state=?6,agenda=CASE WHEN agenda_own THEN agenda ELSE ?7 END,files=?8,open=?9,item=?10",
            params![id, p.id, m.id, m.title, m.began as i64, state, js(&m.agenda), js(&m.files), m.open, on])?;
        if on != was_on { say(&t, p.id, "agenda.item", &serde_json::json!({"meeting": id, "item": on, "title": m.item.and_then(|n| m.agenda.get(n - 1)).map(|i| &i.title)}))? }
        if state != was {
            let kind = match (was.as_str(), state.as_str()) { ("idle", "active") => Some("meeting.started"), (_, "recess" | "closed") => Some("meeting.paused"), (_, "active") => Some("meeting.resumed"), (_, "ended") => Some("meeting.ended"), _ => None };
            if let Some(k) = kind { say(&t, p.id, k, &serde_json::json!({"meeting": id, "title": m.title, "state": state}))? }
            // The meeting that was planned for about now is this one, and its link leads here.
            if was == "idle" && state == "active" {
                // The one the clerk chose, whenever it is; or else the one it is likely to be.
                t.execute("UPDATE plans SET meeting=?1 WHERE id=?2 AND place=?3 AND meeting IS NULL AND NOT EXISTS(SELECT 1 FROM plans WHERE meeting=?1)", params![id, m.plan, p.id])?;
                t.execute("UPDATE plans SET meeting=?1 WHERE id=(SELECT id FROM plans WHERE place=?2 AND meeting IS NULL AND NOT cancelled AND abs(at-?3)<=?4 ORDER BY lower(title)<>lower(?5),abs(at-?3) LIMIT 1)
                    AND NOT EXISTS(SELECT 1 FROM plans WHERE meeting=?1)", params![id, p.id, now() as i64, NEAR_MS, m.title])?;
            }
            if state == "ended" { t.execute("UPDATE meetings SET ended_at=? WHERE id=? AND ended_at IS NULL", params![now() as i64, id])?; }
        }
        t.commit()?;
        Ok(id)
    }

    /// Lines from number `from` on.  Those that are here already stay: they may have been corrected.
    pub fn add_lines(&self, place: i64, id: &str, from: usize, lines: &[Segment]) -> R<usize> {
        let mut c = self.lock();
        let t = c.transaction()?;
        let have: i64 = t.query_row("SELECT line_count FROM meetings WHERE id=? AND place=?", params![id, place], |r| r.get(0))?;
        let mut n = have as usize;
        if from <= n {
            for (i, l) in lines.iter().enumerate().skip(n - from) {
                let i = (from + i) as i64;
                t.execute("INSERT INTO lines VALUES(?1,?2,?3,?4,?5,?6,?6)", params![id, i, l.start_ms as i64, l.end_ms as i64, l.speaker, l.text])?;
                t.execute("INSERT INTO words(rowid,text,speaker) SELECT n*1000000+?2,?3,?4 FROM meetings WHERE id=?1", params![id, i, l.text, l.speaker])?;
                say(&t, place, "transcript.segment", &serde_json::json!({"meeting": id, "line": i, "start_ms": l.start_ms, "end_ms": l.end_ms, "speaker": l.speaker, "text": l.text}))?;
                n += 1;
            }
            t.execute("UPDATE meetings SET line_count=? WHERE id=?", params![n as i64, id])?;
        }
        t.commit()?;
        Ok(n)
    }
    pub fn lines(&self, id: &str, from_ms: u64) -> R<Vec<Segment>> {
        let c = self.lock();
        let mut s = c.prepare_cached("SELECT start_ms,end_ms,speaker,text FROM lines WHERE meeting=? AND end_ms>=? ORDER BY i")?;
        let r = s.query_map(params![id, from_ms as i64], |r| Ok(Segment { start_ms: r.get::<_, i64>(0)? as u64, end_ms: r.get::<_, i64>(1)? as u64, speaker: r.get(2)?, text: r.get(3)? }))?.collect(); r
    }
    pub fn line_count(&self, id: &str) -> R<usize> { self.lock().query_row("SELECT line_count FROM meetings WHERE id=?", [id], |r| r.get::<_, i64>(0)).map(|n| n as usize) }
    pub fn files(&self, id: &str) -> R<Vec<String>> { let c = self.lock(); let mut s = c.prepare_cached("SELECT file FROM files WHERE meeting=?")?; let r = s.query_map([id], |r| r.get(0))?.collect(); r }
    pub fn has_file(&self, id: &str, file: &str, size: u64, sha: &str) -> R<()> { self.lock().execute("INSERT OR REPLACE INTO files VALUES(?,?,?,?)", params![id, file, size as i64, sha]).map(|_| ()) }
}

/// After the meeting.
impl Db {
    /// Meetings that are over, whose recordings are all here, and whose video is not made or no longer right.
    pub fn unmade(&self) -> R<Vec<Row>> {
        let ready = |m: &Row| -> R<bool> { let here = self.files(&m.id)?; Ok(m.files.iter().all(|(f, _)| here.contains(f))) };
        let all: Vec<Row> = { let c = self.lock(); let mut s = c.prepare_cached(&format!("SELECT {ROW} FROM meetings WHERE state='ended' AND NOT open AND NOT withdrawn AND files<>'[]' AND made_no<>cut_no"))?; let r = s.query_map([], row)?.collect::<R<_>>()?; r };
        all.into_iter().filter_map(|m| match ready(&m) { Ok(true) => Some(Ok(m)), Ok(false) => None, Err(e) => Some(Err(e)) }).collect()
    }
    /// The video is there.  False when it is no longer the one that is wanted.
    pub fn made(&self, m: &Row, spans: &[(u64, u64, u64)]) -> R<bool> {
        let mut c = self.lock();
        let t = c.transaction()?;
        let first: bool = t.query_row("SELECT NOT master FROM meetings WHERE id=?", [&m.id], |r| r.get(0))?;
        let n = t.execute("UPDATE meetings SET master=1,spans=?,made_no=? WHERE id=? AND cut_no=? AND NOT withdrawn", params![js(&spans), m.cut_no, m.id, m.cut_no])?;
        if n == 1 && first { say(&t, m.place, "meeting.archived", &serde_json::json!({"meeting": m.id, "title": m.title}))? }
        t.commit()?;
        Ok(n == 1)
    }
    pub fn cut(&self, id: &str, c: (u64, u64), out: bool) -> R<bool> {
        let mut db = self.lock();
        let t = db.transaction()?;
        let mut cuts: Vec<(u64, u64)> = serde_json::from_str(&t.query_row("SELECT cuts FROM meetings WHERE id=?", [id], |r| r.get::<_, String>(0))?).unwrap_or_default();
        if cuts.contains(&c) == out { return Ok(false) }
        if out { cuts.push(c) } else { cuts.retain(|x| *x != c) }
        t.execute("UPDATE meetings SET cuts=?,cut_no=cut_no+1 WHERE id=?", params![js(&cuts), id])?;
        note(&t, id, &format!("{} {}-{} ms", if out { "taken out" } else { "put back" }, c.0, c.1))?;
        t.commit()?;
        Ok(true)
    }
    pub fn withdraw(&self, place: i64, id: &str) -> R<()> {
        let mut c = self.lock();
        let t = c.transaction()?;
        t.execute("UPDATE meetings SET withdrawn=1,out_no=0 WHERE id=?", [id])?;
        note(&t, id, "withdrawn")?;
        say(&t, place, "meeting.withdrawn", &serde_json::json!({"meeting": id}))?;
        t.commit()
    }
    pub fn approve_captions(&self, place: i64, id: &str) -> R<()> {
        let mut c = self.lock();
        let t = c.transaction()?;
        t.execute("UPDATE meetings SET captions_ok_at=? WHERE id=?", params![now() as i64, id])?;
        note(&t, id, "captions approved")?;
        say(&t, place, "captions.approved", &serde_json::json!({"meeting": id}))?;
        t.commit()
    }
    pub fn correct(&self, id: &str, i: i64, text: Option<&str>, speaker: Option<&str>) -> R<bool> {
        let mut c = self.lock();
        let t = c.transaction()?;
        if t.execute("UPDATE lines SET text=coalesce(?3,text),speaker=coalesce(?4,speaker) WHERE meeting=?1 AND i=?2", params![id, i, text, speaker])? == 0 { return Ok(false) }
        t.execute("UPDATE words SET text=coalesce(?3,text),speaker=coalesce(?4,speaker) WHERE rowid=(SELECT n*1000000+?2 FROM meetings WHERE id=?1)", params![id, i, text, speaker])?;
        t.commit()?;
        Ok(true)
    }
    /// Each line, and what the machine heard where that is something else now.
    pub fn lines_to_correct(&self, id: &str) -> R<Vec<(i64, Segment, Option<String>)>> {
        let c = self.lock();
        let mut s = c.prepare_cached("SELECT i,start_ms,end_ms,speaker,text,nullif(heard,text) FROM lines WHERE meeting=? ORDER BY i")?;
        let r = s.query_map([id], |r| Ok((r.get(0)?, Segment { start_ms: r.get::<_, i64>(1)? as u64, end_ms: r.get::<_, i64>(2)? as u64, speaker: r.get(3)?, text: r.get(4)? }, r.get(5)?)))?.collect(); r
    }
    /// A new agenda after the meeting, if it still is what the clerk saw.
    pub fn set_agenda(&self, place: i64, id: &str, was: &[Item], new: &[Item]) -> R<bool> {
        let mut c = self.lock();
        let t = c.transaction()?;
        let now: Vec<Item> = serde_json::from_str(&t.query_row("SELECT agenda FROM meetings WHERE id=?", [id], |r| r.get::<_, String>(0))?).unwrap_or_default();
        if now != was { return Ok(false) }
        t.execute("UPDATE meetings SET agenda=?,agenda_own=1 WHERE id=?", params![js(&new), id])?;
        note(&t, id, "agenda changed")?;
        say(&t, place, "agenda.changed", &serde_json::json!({"meeting": id, "agenda": new}))?;
        t.commit()?;
        Ok(true)
    }
    /// Put one word or name in place of another in every line, or only say where it stands.
    pub fn replace(&self, id: &str, from: &str, to: &str, look: bool) -> R<Vec<i64>> {
        let mut c = self.lock();
        let t = c.transaction()?;
        let all: Vec<(i64, String, String)> = { let mut s = t.prepare_cached("SELECT i,text,speaker FROM lines WHERE meeting=? ORDER BY i")?; let r = s.query_map([id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<R<_>>()?; r };
        let mut hit = Vec::new();
        for (i, text, speaker) in all {
            let (new, who) = (put_words(&text, from, to), if speaker == from { to } else { &speaker });
            if new.is_none() && speaker != from { continue }
            hit.push(i);
            if look { continue }
            let new = new.as_deref().unwrap_or(&text);
            t.execute("UPDATE lines SET text=?3,speaker=?4 WHERE meeting=?1 AND i=?2", params![id, i, new, who])?;
            t.execute("UPDATE words SET text=?3,speaker=?4 WHERE rowid=(SELECT n*1000000+?2 FROM meetings WHERE id=?1)", params![id, i, new, who])?;
        }
        if !look && !hit.is_empty() { note(&t, id, &format!("\"{from}\" became \"{to}\" in {} lines", hit.len()))?; }
        t.commit()?;
        Ok(hit)
    }
    pub fn log(&self, id: &str) -> R<Vec<(i64, String)>> { let c = self.lock(); let mut s = c.prepare_cached("SELECT at,what FROM log WHERE meeting=? ORDER BY at")?; let r = s.query_map([id], |r| Ok((r.get(0)?, r.get(1)?)))?.collect(); r }

    /// Lines with all these words, newest meeting first.
    pub fn search(&self, place: i64, words: &str) -> R<Vec<(Row, Segment)>> {
        // Each word in quotation marks, so that none is taken for a command; the last may be half written.
        let q: Vec<String> = words.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).take(10).map(|w| format!("\"{w}\"")).collect();
        if q.is_empty() { return Ok(vec![]) }
        let found: Vec<(String, Segment)> = {
            let c = self.lock();
            let mut s = c.prepare_cached("SELECT m.id,l.start_ms,l.end_ms,l.speaker,l.text FROM words w JOIN meetings m ON m.n=w.rowid/1000000 JOIN lines l ON l.meeting=m.id AND l.i=w.rowid%1000000
                WHERE words MATCH ? AND m.place=? AND NOT m.withdrawn ORDER BY m.began DESC,l.i LIMIT 300")?;
            let r = s.query_map(params![format!("{}*", q.join(" ")), place], |r| Ok((r.get(0)?, Segment { start_ms: r.get::<_, i64>(1)? as u64, end_ms: r.get::<_, i64>(2)? as u64, speaker: r.get(3)?, text: r.get(4)? })))?.collect::<R<_>>()?; r
        };
        let mut meetings = std::collections::HashMap::new();
        let mut out = Vec::new();
        for (id, l) in found {
            if !meetings.contains_key(&id) { if let Some(m) = self.meeting(&id)? { meetings.insert(id.clone(), m); } }
            if let Some(m) = meetings.get(&id).filter(|m| !crate::archive::is_cut(&m.cuts, l.start_ms, l.end_ms)) { out.push((m.clone(), l)) }
        }
        Ok(out)
    }

    pub fn keep_days(&self, place: i64, days: Option<i64>) -> R<()> { self.lock().execute("UPDATE places SET keep_days=? WHERE id=?", params![days, place]).map(|_| ()) }
    pub fn archive(&self, place: i64, on: bool) -> R<()> { self.lock().execute("UPDATE places SET archive=? WHERE id=?", params![on, place]).map(|_| ()) }
    pub fn outlived(&self, now: u64) -> R<Vec<String>> {
        let c = self.lock();
        let mut s = c.prepare_cached("SELECT m.id FROM meetings m JOIN places p ON p.id=m.place WHERE m.state='ended' AND p.keep_days IS NOT NULL AND m.ended_at+p.keep_days*86400000<?")?;
        let r = s.query_map([now as i64], |r| r.get(0))?.collect(); r
    }
    pub fn copy(&self, to: &Path) -> R<()> { self.lock().execute("VACUUM INTO ?", [to.to_string_lossy()]).map(|_| ()) }
    /// Two new keys; the old ones, and those made with them, are worth nothing from now on.
    pub fn new_keys(&self, place: i64) -> R<(String, String)> {
        let (chamber, admin) = (secret(), secret());
        self.lock().execute("UPDATE places SET chamber_key=?,admin_key=? WHERE id=?", params![hash(&chamber), hash(&admin), place])?;
        self.lock().execute("DELETE FROM keys WHERE place=?", [place])?;
        Ok((chamber, admin))
    }
    /// Its meetings have to be forgotten first.
    pub fn remove_place(&self, place: i64) -> R<()> {
        let mut c = self.lock();
        let t = c.transaction()?;
        t.execute("DELETE FROM events WHERE place=?", [place])?;
        t.execute("DELETE FROM plans WHERE place=?", [place])?;
        t.execute("DELETE FROM places WHERE id=?", [place])?;
        t.commit()
    }
    pub fn forget(&self, id: &str) -> R<()> {
        let mut c = self.lock();
        let t = c.transaction()?;
        t.execute("DELETE FROM words WHERE rowid IN (SELECT m.n*1000000+l.i FROM meetings m JOIN lines l ON l.meeting=m.id WHERE m.id=?)", [id])?;
        t.execute("DELETE FROM events WHERE json_extract(body,'$.meeting')=?", [id])?;
        t.execute("DELETE FROM meetings WHERE id=?", [id])?;
        t.commit()
    }

    // ---- the municipality's other systems ----

    pub fn hooks(&self, place: Option<i64>) -> R<Vec<Hook>> {
        let c = self.lock();
        let mut s = c.prepare_cached("SELECT id,place,url,secret,kinds,wrong,(SELECT count(*) FROM deliveries WHERE hook=hooks.id) FROM hooks WHERE ?1 IS NULL OR place=?1 ORDER BY id")?;
        let r = s.query_map([place], |r| Ok(Hook { id: r.get(0)?, place: r.get(1)?, url: r.get(2)?, secret: r.get(3)?, kinds: serde_json::from_str(&r.get::<_, String>(4)?).unwrap_or_default(), wrong: r.get(5)?, waiting: r.get(6)? }))?.collect(); r
    }
    /// A new one, which is greeted at once.  The greeting shows that it is reached and can check the signature.
    pub fn add_hook(&self, p: &Place, url: &str, kinds: &[String]) -> R<(i64, String)> {
        let mut c = self.lock();
        let t = c.transaction()?;
        let secret = secret();
        t.execute("INSERT INTO hooks(place,url,secret,kinds) VALUES(?,?,?,?)", params![p.id, url, secret, js(&kinds)])?;
        let id = t.last_insert_rowid();
        t.execute("INSERT INTO events(place,kind,body,at) VALUES(?,'hello',?,?)", params![p.id, serde_json::json!({"municipality": p.name, "webhook": id}).to_string(), now() as i64])?;
        t.execute("INSERT INTO deliveries(hook,event) VALUES(?,?)", params![id, t.last_insert_rowid()])?;
        t.commit()?;
        Ok((id, secret))
    }
    pub fn drop_hook(&self, place: i64, id: i64) -> R<bool> { self.lock().execute("DELETE FROM hooks WHERE id=? AND place=?", params![id, place]).map(|n| n > 0) }
    /// The oldest message for it, when it is time to try it: later ones wait for it.
    pub fn next_event(&self, hook: i64, now: u64) -> R<Option<Event>> {
        self.lock().query_row("SELECT e.id,kind,body,at,tries,next_at FROM deliveries d JOIN events e ON e.id=d.event WHERE d.hook=? ORDER BY d.event LIMIT 1", [hook], |r| Ok((r.get::<_, i64>(5)?, Event { id: r.get(0)?, kind: r.get(1)?, body: r.get(2)?, at: r.get(3)?, tries: r.get(4)? })))
            .optional().map(|e| e.filter(|(at, _)| *at <= now as i64).map(|(_, e)| e))
    }
    pub fn event_taken(&self, hook: i64, id: i64) -> R<()> {
        let c = self.lock();
        c.execute("DELETE FROM deliveries WHERE hook=? AND event=?", params![hook, id])?;
        c.execute("UPDATE hooks SET wrong=NULL WHERE id=? AND wrong IS NOT NULL", [hook]).map(|_| ())
    }
    pub fn event_later(&self, hook: i64, id: i64, at: u64, wrong: &str) -> R<()> {
        let c = self.lock();
        c.execute("UPDATE deliveries SET tries=tries+1,next_at=? WHERE hook=? AND event=?", params![at as i64, hook, id])?;
        c.execute("UPDATE hooks SET wrong=? WHERE id=?", params![wrong, hook]).map(|_| ())
    }
    /// What has happened after number `after`, for a system that asks instead of being told.
    pub fn events(&self, place: i64, after: i64, kinds: &[String], most: i64) -> R<Vec<Event>> {
        let c = self.lock();
        let mut s = c.prepare_cached("SELECT id,kind,body,at FROM events WHERE place=?1 AND id>?2 AND EXISTS(SELECT 1 FROM json_each(?3) WHERE events.kind GLOB value) ORDER BY id LIMIT ?4")?;
        let r = s.query_map(params![place, after, js(&kinds), most], |r| Ok(Event { id: r.get(0)?, kind: r.get(1)?, body: r.get(2)?, at: r.get(3)?, tries: 0 }))?.collect(); r
    }
    /// The number of the last one there has been, also when it is forgotten.
    pub fn last_event(&self) -> R<i64> { self.lock().query_row("SELECT coalesce((SELECT seq FROM sqlite_sequence WHERE name='events'),0)", [], |r| r.get(0)) }
    /// A system that has been away for longer than this is not told of it.
    pub fn forget_events(&self, before: u64) -> R<usize> { self.lock().execute("DELETE FROM events WHERE at<?", [before as i64]) }

    pub fn keys(&self, place: i64) -> R<Vec<Key>> {
        let c = self.lock();
        let mut s = c.prepare_cached("SELECT id,name,can,made_at,used_at FROM keys WHERE place=? ORDER BY id")?;
        let r = s.query_map([place], |r| Ok(Key { id: r.get(0)?, name: r.get(1)?, can: serde_json::from_str(&r.get::<_, String>(2)?).unwrap_or_default(), made_at: r.get::<_, i64>(3)? as u64, used_at: r.get::<_, Option<i64>>(4)?.map(|t| t as u64) }))?.collect(); r
    }
    /// The key itself is given back this once; only its hash is kept.
    pub fn add_key(&self, place: i64, name: &str, can: &[String]) -> R<(i64, String)> {
        let (c, key) = (self.lock(), secret());
        c.execute("INSERT INTO keys(place,name,hash,can,made_at) VALUES(?,?,?,?,?)", params![place, name, hash(&key), js(&can), now() as i64])?;
        Ok((c.last_insert_rowid(), key))
    }
    pub fn drop_key(&self, place: i64, id: i64) -> R<bool> { self.lock().execute("DELETE FROM keys WHERE id=? AND place=?", params![id, place]).map(|n| n > 0) }

    pub fn set_look(&self, place: i64, look: &crate::look::Look) -> R<()> { self.lock().execute("UPDATE places SET look=? WHERE id=?", params![js(look), place]).map(|_| ()) }
    pub fn logo(&self, place: i64) -> R<Option<(String, Vec<u8>)>> { self.lock().query_row("SELECT kind,bytes FROM logos WHERE place=?", [place], |r| Ok((r.get(0)?, r.get(1)?))).optional() }
    pub fn set_logo(&self, place: i64, logo: Option<(&str, &[u8])>) -> R<()> {
        let c = self.lock();
        match logo { Some((kind, bytes)) => c.execute("INSERT OR REPLACE INTO logos VALUES(?,?,?)", params![place, kind, bytes]), None => c.execute("DELETE FROM logos WHERE place=?", [place]) }.map(|_| ())
    }
}
/// A planned meeting this near to when one starts is taken to be that one.
const NEAR_MS: i64 = 3 * 3600 * 1000;
/// A meeting that is to be.
#[derive(Debug, Clone)]
pub struct Plan { pub id: i64, pub place: i64, pub title: String, pub at: u64, pub room: String, pub agenda: Vec<String>, pub words: Vec<String>, pub cancelled: bool,
    /// How often it has changed, which calendars go by, and when it last did.
    pub changes: i64, pub changed_at: u64, pub meeting: Option<String> }
/// What somebody thinks a line should be.
#[derive(Debug, Clone, PartialEq)]
pub struct Tip { pub id: i64, pub line: i64, pub speaker: String, pub text: String, pub at: u64 }
#[derive(Debug, PartialEq)]
pub enum Used { Yes, Gone, Changed }
const PLAN: &str = "id,place,title,at,room,agenda,cancelled,changes,changed_at,meeting,words";
fn plan(r: &rusqlite::Row) -> R<Plan> {
    Ok(Plan { id: r.get(0)?, place: r.get(1)?, title: r.get(2)?, at: r.get::<_, i64>(3)? as u64, room: r.get(4)?, agenda: serde_json::from_str(&r.get::<_, String>(5)?).unwrap_or_default(), cancelled: r.get(6)?, changes: r.get(7)?, changed_at: r.get::<_, i64>(8)? as u64, meeting: r.get(9)?, words: serde_json::from_str(&r.get::<_, String>(10)?).unwrap_or_default() })
}
/// The timetable.
impl Db {
    pub fn plan(&self, id: i64) -> R<Option<Plan>> { self.lock().query_row(&format!("SELECT {PLAN} FROM plans WHERE id=?"), [id], plan).optional() }
    /// The one that became this meeting.
    pub fn plan_of(&self, meeting: &str) -> R<Option<Plan>> { self.lock().query_row(&format!("SELECT {PLAN} FROM plans WHERE meeting=? LIMIT 1"), [meeting], plan).optional() }
    /// Those from `since` on, the first one first.
    pub fn plans(&self, place: i64, since: u64) -> R<Vec<Plan>> {
        let c = self.lock();
        let mut s = c.prepare_cached(&format!("SELECT {PLAN} FROM plans WHERE place=? AND at>=? ORDER BY at,id"))?;
        let r = s.query_map(params![place, since as i64], plan)?.collect(); r
    }
    /// A new one when it has no number; false when there is none to change.
    pub fn set_plan(&self, p: &Plan) -> R<Option<i64>> {
        let mut c = self.lock();
        let t = c.transaction()?;
        let (id, at) = (p.id, now() as i64);
        let n = if id == 0 { t.execute("INSERT INTO plans(place,title,at,room,agenda,cancelled,changed_at,words) VALUES(?,?,?,?,?,?,?,?)", params![p.place, p.title, p.at as i64, p.room, js(&p.agenda), p.cancelled, at, js(&p.words)])? }
            else { t.execute("UPDATE plans SET title=?3,at=?4,room=?5,agenda=?6,cancelled=?7,changes=changes+1,changed_at=?8,words=?9 WHERE id=?1 AND place=?2", params![id, p.place, p.title, p.at as i64, p.room, js(&p.agenda), p.cancelled, at, js(&p.words)])? };
        if n == 0 { return Ok(None) }
        let id = if id == 0 { t.last_insert_rowid() } else { id };
        say(&t, p.place, "timetable.changed", &serde_json::json!({"plan": id, "title": p.title, "at": p.at, "cancelled": p.cancelled}))?;
        t.commit()?;
        Ok(Some(id))
    }
    pub fn drop_plan(&self, place: i64, id: i64) -> R<bool> {
        let mut c = self.lock();
        let t = c.transaction()?;
        let n = t.execute("DELETE FROM plans WHERE id=? AND place=?", params![id, place])?;
        if n > 0 { say(&t, place, "timetable.changed", &serde_json::json!({"plan": id, "removed": true}))? }
        t.commit()?;
        Ok(n > 0)
    }
}
/// What the public says is wrong.  It changes nothing until the clerk uses it.
impl Db {
    /// False when the meeting has as many as it can take.  The same one twice is one.
    pub fn tip(&self, id: &str, line: i64, speaker: &str, text: &str, most: i64) -> R<bool> {
        let c = self.lock();
        if c.query_row("SELECT count(*) FROM tips WHERE meeting=?", [id], |r| r.get::<_, i64>(0))? >= most { return Ok(false) }
        let new = c.execute("INSERT OR IGNORE INTO tips(meeting,i,speaker,text,at) VALUES(?,?,?,?,?)", params![id, line, speaker, text, now() as i64])? > 0;
        if new {
            let place = c.query_row("SELECT place FROM meetings WHERE id=?", [id], |r| r.get(0))?;
            say(&c, place, "suggestion.received", &serde_json::json!({"meeting": id, "line": line, "speaker": speaker, "text": text}))?;
        }
        Ok(true)
    }
    pub fn tips(&self, id: &str) -> R<Vec<Tip>> {
        let c = self.lock();
        let mut s = c.prepare_cached("SELECT id,i,speaker,text,at FROM tips WHERE meeting=? ORDER BY i,id")?;
        let r = s.query_map([id], |r| Ok(Tip { id: r.get(0)?, line: r.get(1)?, speaker: r.get(2)?, text: r.get(3)?, at: r.get::<_, i64>(4)? as u64 }))?.collect(); r
    }
    pub fn tip_count(&self, id: &str) -> R<i64> { self.lock().query_row("SELECT count(*) FROM tips WHERE meeting=?", [id], |r| r.get(0)) }
    /// Put a tip in its line's place, if the line still is what the clerk saw.
    pub fn use_tip(&self, id: &str, tip: i64, saw: (&str, &str)) -> R<Used> {
        let mut c = self.lock();
        let t = c.transaction()?;
        let found: Option<(i64, String, String, String, String)> = t.query_row("SELECT l.i,l.speaker,l.text,t.speaker,t.text FROM tips t JOIN lines l ON l.meeting=t.meeting AND l.i=t.i WHERE t.meeting=? AND t.id=?", params![id, tip], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))).optional()?;
        let Some((i, who, text, new_who, new)) = found else { return Ok(Used::Gone) };
        if (who.as_str(), text.as_str()) != saw { return Ok(Used::Changed) }
        t.execute("UPDATE lines SET text=?3,speaker=?4 WHERE meeting=?1 AND i=?2", params![id, i, new, new_who])?;
        t.execute("UPDATE words SET text=?3,speaker=?4 WHERE rowid=(SELECT n*1000000+?2 FROM meetings WHERE id=?1)", params![id, i, new, new_who])?;
        t.execute("DELETE FROM tips WHERE id=?", [tip])?;
        note(&t, id, &format!("a suggestion from the public was used in line {}", i + 1))?;
        t.commit()?;
        Ok(Used::Yes)
    }
    pub fn drop_tip(&self, id: &str, tip: i64) -> R<bool> { self.lock().execute("DELETE FROM tips WHERE meeting=? AND id=?", params![id, tip]).map(|n| n > 0) }
}
/// Something that has happened, as the municipality's other systems are told it.
pub struct Event { pub id: i64, pub kind: String, pub body: String, pub at: i64, pub tries: u32 }
impl Event { pub fn text(&self) -> String { format!("{{\"id\":{},\"type\":\"{}\",\"at\":{},\"data\":{}}}", self.id, self.kind, self.at, self.body) } }
/// A system that is told.
#[derive(Debug, Clone)]
pub struct Hook { pub id: i64, pub place: i64, pub url: String, pub secret: String, pub kinds: Vec<String>, pub wrong: Option<String>, pub waiting: i64 }
/// A key that may do some things only.
pub struct Key { pub id: i64, pub name: String, pub can: Vec<String>, pub made_at: u64, pub used_at: Option<u64> }
/// `text` with whole words changed, or nothing when they are not in it.
fn put_words(text: &str, from: &str, to: &str) -> Option<String> {
    let (mut out, mut done) = (String::new(), 0);
    for (at, _) in text.match_indices(from) {
        let end = at + from.len();
        if text[..at].chars().next_back().is_some_and(char::is_alphanumeric) || text[end..].chars().next().is_some_and(char::is_alphanumeric) { continue }
        out.push_str(&text[done..at]); out.push_str(to);
        done = end;
    }
    (done > 0).then(|| out + &text[done..])
}
fn note(c: &Connection, id: &str, what: &str) -> R<()> { c.execute("INSERT INTO log VALUES(?,?,?)", params![id, now() as i64, what]).map(|_| ()) }

/// Something others are to be told, in the same transaction as what it is about.
pub fn say(c: &Connection, place: i64, kind: &str, body: &serde_json::Value) -> R<()> {
    c.execute("INSERT INTO events(place,kind,body,at) VALUES(?,?,?,?)", params![place, kind, body.to_string(), now() as i64])?;
    c.execute("INSERT INTO deliveries(hook,event) SELECT id,?1 FROM hooks WHERE place=?2 AND EXISTS(SELECT 1 FROM json_each(kinds) WHERE ?3 GLOB value)", params![c.last_insert_rowid(), place, kind]).map(|_| ())
}
fn js(v: &impl serde::Serialize) -> String { serde_json::to_string(v).unwrap_or_else(|_| "[]".into()) }
fn place(r: &rusqlite::Row) -> R<Place> { Ok(Place { id: r.get(0)?, slug: r.get(1)?, name: r.get(2)?, keep_days: r.get(3)?, archive: r.get(4)?, look: serde_json::from_str(&r.get::<_, String>(5)?).unwrap_or_default() }) }
const PLACE: &str = "id,slug,name,keep_days,archive,look";
const ROW: &str = "id,place,title,began,state,agenda,files,open,spans,master,ended_at,captions_ok_at,withdrawn,draft,draft_no,approved_no,out_no,cuts,cut_no,made_no,item,(SELECT archive FROM places WHERE places.id=meetings.place)";
fn row(r: &rusqlite::Row) -> R<Row> {
    fn un<T: serde::de::DeserializeOwned + Default>(s: String) -> T { serde_json::from_str(&s).unwrap_or_default() }
    let at = |v: Option<i64>| v.map(|v| v as u64);
    Ok(Row { id: r.get(0)?, place: r.get(1)?, title: r.get(2)?, began: r.get::<_, i64>(3)? as u64, state: r.get(4)?, agenda: un(r.get(5)?), files: un(r.get(6)?), open: r.get(7)?, spans: un(r.get(8)?), master: r.get(9)?,
        ended_at: at(r.get(10)?), captions_ok_at: at(r.get(11)?), withdrawn: r.get(12)?, draft: r.get::<_, Option<String>>(13)?.and_then(|s| serde_json::from_str(&s).ok()), draft_no: r.get(14)?, approved_no: r.get(15)?, out_no: r.get(16)?, cuts: un(r.get(17)?), cut_no: r.get(18)?, made_no: r.get(19)?, item: r.get::<_, Option<i64>>(20)?.map(|n| n as usize), archive: r.get(21)? })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn line(t: u64) -> Segment { Segment { start_ms: t, end_ms: t + 1, speaker: String::new(), text: format!("linje {t}") } }
    #[test]
    fn only_whole_words_are_changed() {
        assert_eq!(put_words("Per og Person, per. Per", "Per", "Pär").unwrap(), "Pär og Person, per. Pär");
        assert_eq!(put_words("Åper", "per", "x"), None);
        assert_eq!(put_words("Kari Nordman sa", "Kari Nordman", "Kari Nordmann").unwrap(), "Kari Nordmann sa");
    }
    #[test]
    fn a_plan_leads_to_the_meeting_it_became() {
        let d = Db::open(Path::new(":memory:")).unwrap();
        let (chamber, _) = d.add_place("svaledal", "Svaledal").unwrap();
        let p = d.chamber(&chamber).unwrap().unwrap();
        let hour = 3_600_000;
        let make = |title: &str, at: u64, cancelled| d.set_plan(&Plan { id: 0, place: p.id, title: title.into(), at, room: String::new(), agenda: vec![], words: vec![], cancelled, changes: 0, changed_at: 0, meeting: None }).unwrap().unwrap();
        let (off, near, named, later) = (make("Kommunestyret", now(), true), make("Formannskapet", now(), false), make("kommunestyret", now() + hour, false), make("Kommunestyret", now() + 30 * hour, false));
        let mut m = Meeting { id: "1".into(), title: "Kommunestyret".into(), began: 0, state: Some(State::Idle), agenda: vec![], item: None, files: vec![], open: true, lines: 0, plan: None };
        let of = |id| d.plan(id).unwrap().unwrap().meeting;
        d.take(&p, &m).unwrap(); assert_eq!(of(named), None, "it has not started");
        m.state = Some(State::Active); let id = d.take(&p, &m).unwrap();
        assert_eq!([of(off), of(near), of(named), of(later)], [None, None, Some(id.clone()), None]);
        m.state = Some(State::Recess); d.take(&p, &m).unwrap(); m.state = Some(State::Active); d.take(&p, &m).unwrap(); assert_eq!(of(near), None, "one meeting is one plan");
        d.forget(&id).unwrap(); assert_eq!(of(named), None);
        let chosen = make("Formannskapet", now() + 9 * 24 * 3600 * 1000, false); let nearer = make("Kommunestyret", now(), false);
        let mut m = Meeting { id: "9".into(), plan: Some(chosen), state: Some(State::Idle), ..m }; d.take(&p, &m).unwrap(); assert_eq!(of(chosen), None, "it has not begun");
        m.state = Some(State::Active); d.take(&p, &m).unwrap(); assert_eq!((of(chosen), of(nearer)), (Some(format!("{}-9", p.slug)), None), "the clerk's choice counts");
        assert!(d.set_plan(&Plan { place: p.id + 1, ..d.plan(near).unwrap().unwrap() }).unwrap().is_none() && !d.drop_plan(p.id + 1, near).unwrap(), "another municipality can't change it");
    }
    #[test]
    fn a_tip_never_writes_over_what_a_clerk_has_done() {
        let d = Db::open(Path::new(":memory:")).unwrap();
        let (chamber, _) = d.add_place("svaledal", "Svaledal").unwrap();
        let p = d.chamber(&chamber).unwrap().unwrap();
        let id = d.take(&p, &Meeting { id: "1".into(), title: "M".into(), began: 0, state: Some(State::Active), agenda: vec![], item: None, files: vec![], open: true, lines: 0, plan: None }).unwrap();
        d.add_lines(p.id, &id, 0, &[line(1), line(2)]).unwrap();
        for _ in 0..2 { assert!(d.tip(&id, 0, "Kari", "linje én", 2).unwrap()) }
        assert_eq!(d.tip_count(&id).unwrap(), 1, "twice is once");
        assert_eq!(d.lines(&id, 0).unwrap()[0], line(1), "nothing changes by itself");
        let tip = d.tips(&id).unwrap()[0].id;
        d.correct(&id, 0, Some("linje 1!"), None).unwrap();
        assert_eq!(d.use_tip(&id, tip, ("", "linje 1")).unwrap(), Used::Changed);
        assert_eq!(d.use_tip(&id, tip, ("", "linje 1!")).unwrap(), Used::Yes);
        assert_eq!((d.lines(&id, 0).unwrap()[0].text.as_str(), d.lines(&id, 0).unwrap()[0].speaker.as_str()), ("linje én", "Kari"));
        assert_eq!(d.use_tip(&id, tip, ("Kari", "linje én")).unwrap(), Used::Gone);
        assert!(d.tip(&id, 0, "", "a", 2).unwrap() && d.tip(&id, 0, "", "b", 2).unwrap() && !d.tip(&id, 0, "", "c", 2).unwrap());
    }
    #[test]
    fn lines_come_twice_or_out_of_turn_and_are_there_once() {
        let d = Db::open(Path::new(":memory:")).unwrap();
        let (chamber, admin) = d.add_place("svaledal", "Svaledal").unwrap();
        assert!(d.chamber(&admin).unwrap().is_none() && d.key(&chamber).unwrap().is_none(), "one key is not the other");
        let p = d.chamber(&chamber).unwrap().unwrap();
        let m = Meeting { id: "1".into(), title: "M".into(), began: 0, state: Some(State::Active), agenda: vec![], item: None, files: vec![], open: true, lines: 0, plan: None };
        let id = d.take(&p, &m).unwrap();
        assert_eq!(d.add_lines(p.id, &id, 0, &[line(1), line(2)]).unwrap(), 2);
        assert_eq!(d.add_lines(p.id, &id, 1, &[line(2), line(3)]).unwrap(), 3);
        assert_eq!(d.add_lines(p.id, &id, 7, &[line(9)]).unwrap(), 3, "a hole is not made");
        assert_eq!(d.lines(&id, 0).unwrap(), [line(1), line(2), line(3)]);
        assert!(d.add_lines(p.id + 1, &id, 3, &[line(4)]).is_err(), "another municipality can't write here");
    }
}
