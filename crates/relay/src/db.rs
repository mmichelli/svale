//! Everything the server remembers, in one SQLite file.
use rusqlite::{params, Connection, OptionalExtension};
use sha2::{Digest, Sha256};
use std::{path::Path, sync::{Mutex, MutexGuard}};
use svale_core::{captions::Segment, link::Meeting, meeting::State};

/// One entry for each version of the tables; a new one is added at the end.
const STEPS: &[&str] = &["
CREATE TABLE places(id INTEGER PRIMARY KEY, slug TEXT UNIQUE NOT NULL, name TEXT NOT NULL, chamber_key TEXT UNIQUE NOT NULL, admin_key TEXT UNIQUE NOT NULL,
  keep_days INTEGER, need_yes INTEGER NOT NULL DEFAULT 1, hook_url TEXT, hook_secret TEXT);
CREATE TABLE meetings(id TEXT PRIMARY KEY, place INTEGER NOT NULL REFERENCES places(id), local TEXT NOT NULL, title TEXT NOT NULL, began INTEGER NOT NULL, state TEXT NOT NULL,
  agenda TEXT NOT NULL DEFAULT '[]', files TEXT NOT NULL DEFAULT '[]', open INTEGER NOT NULL DEFAULT 1, line_count INTEGER NOT NULL DEFAULT 0,
  spans TEXT NOT NULL DEFAULT '[]', master INTEGER NOT NULL DEFAULT 0, ended_at INTEGER, captions_ok_at INTEGER, withdrawn INTEGER NOT NULL DEFAULT 0,
  draft TEXT, draft_no INTEGER NOT NULL DEFAULT 0, approved_no INTEGER NOT NULL DEFAULT 0, out_no INTEGER NOT NULL DEFAULT 0, cuts TEXT NOT NULL DEFAULT '[]', UNIQUE(place, local));
CREATE TABLE lines(meeting TEXT NOT NULL REFERENCES meetings(id) ON DELETE CASCADE, i INTEGER NOT NULL, start_ms INTEGER NOT NULL, end_ms INTEGER NOT NULL, speaker TEXT NOT NULL, text TEXT NOT NULL,
  heard TEXT NOT NULL, PRIMARY KEY(meeting, i)) WITHOUT ROWID;
CREATE TABLE files(meeting TEXT NOT NULL REFERENCES meetings(id) ON DELETE CASCADE, file TEXT NOT NULL, size INTEGER NOT NULL, sha TEXT NOT NULL, PRIMARY KEY(meeting, file)) WITHOUT ROWID;
CREATE TABLE events(id INTEGER PRIMARY KEY AUTOINCREMENT, place INTEGER NOT NULL REFERENCES places(id), kind TEXT NOT NULL, body TEXT NOT NULL, at INTEGER NOT NULL, tries INTEGER NOT NULL DEFAULT 0, next_at INTEGER NOT NULL DEFAULT 0);
CREATE VIRTUAL TABLE words USING fts5(text, speaker, meeting UNINDEXED, i UNINDEXED, tokenize='unicode61 remove_diacritics 0');
"];

pub struct Db(Mutex<Connection>);
#[derive(Debug, Clone)]
pub struct Place { pub id: i64, pub slug: String, pub name: String, pub keep_days: Option<i64>, pub need_yes: bool, pub hook_url: Option<String>, pub hook_secret: Option<String> }
#[derive(Debug, Clone)]
pub struct Row { pub id: String, pub place: i64, pub title: String, pub began: u64, pub state: String, pub agenda: Vec<svale_core::link::Item>, pub files: Vec<(String, u64)>, pub open: bool,
    /// Where each stretch of the master begins, in the meeting's time and the master's, and how long it is.
    pub spans: Vec<(u64, u64, u64)>, pub master: bool, pub ended_at: Option<u64>, pub captions_ok_at: Option<u64>, pub withdrawn: bool,
    pub draft: Option<serde_json::Value>, pub draft_no: i64, pub approved_no: i64, pub out_no: i64, pub cuts: Vec<(u64, u64)> }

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
    fn place_by(&self, col: &str, v: &str) -> R<Option<Place>> {
        self.lock().query_row(&format!("SELECT id,slug,name,keep_days,need_yes,hook_url,hook_secret FROM places WHERE {col}=?"), [v], place).optional()
    }
    pub fn chamber(&self, key: &str) -> R<Option<Place>> { self.place_by("chamber_key", &hash(key)) }
    pub fn admin(&self, key: &str) -> R<Option<Place>> { self.place_by("admin_key", &hash(key)) }
    pub fn place(&self, slug: &str) -> R<Option<Place>> { self.place_by("slug", slug) }
    pub fn places(&self) -> R<Vec<Place>> { let c = self.lock(); let mut s = c.prepare("SELECT id,slug,name,keep_days,need_yes,hook_url,hook_secret FROM places ORDER BY name")?; let r = s.query_map([], place)?.collect(); r }

    pub fn meeting(&self, id: &str) -> R<Option<Row>> { self.lock().query_row(&format!("SELECT {ROW} FROM meetings WHERE id=?"), [id], row).optional() }
    pub fn meetings(&self, place: Option<i64>) -> R<Vec<Row>> {
        let c = self.lock();
        let mut s = c.prepare(&format!("SELECT {ROW} FROM meetings WHERE ?1 IS NULL OR place=?1 ORDER BY began DESC"))?;
        let r = s.query_map([place], row)?.collect(); r
    }

    /// Take over what the chamber says of its meeting, and tell others of a new state.
    pub fn take(&self, p: &Place, m: &Meeting) -> R<String> {
        let id = format!("{}-{}", p.slug, m.id);
        let mut c = self.lock();
        let t = c.transaction()?;
        let old: Option<String> = t.query_row("SELECT state FROM meetings WHERE id=?", [&id], |r| r.get(0)).optional()?;
        let was = old.clone().unwrap_or_else(|| "idle".into());
        // While it changes, the public is shown what was.
        let state = m.state.map_or_else(|| was.clone(), |s| state_name(s).to_string());
        t.execute("INSERT INTO meetings(id,place,local,title,began,state,agenda,files,open) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9)
            ON CONFLICT(id) DO UPDATE SET title=?4,state=?6,agenda=CASE WHEN master THEN agenda ELSE ?7 END,files=?8,open=?9",
            params![id, p.id, m.id, m.title, m.began as i64, state, js(&m.agenda), js(&m.files), m.open])?;
        if state != was {
            let kind = match (was.as_str(), state.as_str()) { ("idle", "active") => Some("meeting.started"), (_, "recess" | "closed") => Some("meeting.paused"), (_, "active") => Some("meeting.resumed"), _ => None };
            if let Some(k) = kind { say(&t, p.id, k, &serde_json::json!({"meeting": id, "title": m.title, "state": state}))? }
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
                t.execute("INSERT INTO words(text,speaker,meeting,i) VALUES(?,?,?,?)", params![l.text, l.speaker, id, i])?;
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

/// Something others are to be told, in the same transaction as what it is about.
pub fn say(c: &Connection, place: i64, kind: &str, body: &serde_json::Value) -> R<()> {
    c.execute("INSERT INTO events(place,kind,body,at) SELECT id,?2,?3,?4 FROM places WHERE id=?1 AND hook_url IS NOT NULL", params![place, kind, body.to_string(), now() as i64]).map(|_| ())
}
fn js(v: &impl serde::Serialize) -> String { serde_json::to_string(v).unwrap_or_else(|_| "[]".into()) }
fn place(r: &rusqlite::Row) -> R<Place> { Ok(Place { id: r.get(0)?, slug: r.get(1)?, name: r.get(2)?, keep_days: r.get(3)?, need_yes: r.get(4)?, hook_url: r.get(5)?, hook_secret: r.get(6)? }) }
const ROW: &str = "id,place,title,began,state,agenda,files,open,spans,master,ended_at,captions_ok_at,withdrawn,draft,draft_no,approved_no,out_no,cuts";
fn row(r: &rusqlite::Row) -> R<Row> {
    fn un<T: serde::de::DeserializeOwned + Default>(s: String) -> T { serde_json::from_str(&s).unwrap_or_default() }
    let at = |v: Option<i64>| v.map(|v| v as u64);
    Ok(Row { id: r.get(0)?, place: r.get(1)?, title: r.get(2)?, began: r.get::<_, i64>(3)? as u64, state: r.get(4)?, agenda: un(r.get(5)?), files: un(r.get(6)?), open: r.get(7)?, spans: un(r.get(8)?), master: r.get(9)?,
        ended_at: at(r.get(10)?), captions_ok_at: at(r.get(11)?), withdrawn: r.get(12)?, draft: r.get::<_, Option<String>>(13)?.and_then(|s| serde_json::from_str(&s).ok()), draft_no: r.get(14)?, approved_no: r.get(15)?, out_no: r.get(16)?, cuts: un(r.get(17)?) })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn line(t: u64) -> Segment { Segment { start_ms: t, end_ms: t + 1, speaker: String::new(), text: format!("linje {t}") } }
    #[test]
    fn lines_come_twice_or_out_of_turn_and_are_there_once() {
        let d = Db::open(Path::new(":memory:")).unwrap();
        let (chamber, admin) = d.add_place("svaledal", "Svaledal").unwrap();
        assert!(d.chamber(&admin).unwrap().is_none() && d.admin(&chamber).unwrap().is_none(), "one key is not the other");
        let p = d.chamber(&chamber).unwrap().unwrap();
        let m = Meeting { id: "1".into(), title: "M".into(), began: 0, state: Some(State::Active), agenda: vec![], files: vec![], open: true, lines: 0 };
        let id = d.take(&p, &m).unwrap();
        assert_eq!(d.add_lines(p.id, &id, 0, &[line(1), line(2)]).unwrap(), 2);
        assert_eq!(d.add_lines(p.id, &id, 1, &[line(2), line(3)]).unwrap(), 3);
        assert_eq!(d.add_lines(p.id, &id, 7, &[line(9)]).unwrap(), 3, "a hole is not made");
        assert_eq!(d.lines(&id, 0).unwrap(), [line(1), line(2), line(3)]);
        assert!(d.add_lines(p.id + 1, &id, 3, &[line(4)]).is_err(), "another municipality can't write here");
    }
}
