//! What is kept on disk about a meeting.  Written whole beside the old file
//! and put in its place, so that a power cut leaves the one or the other.
use serde::{Deserialize, Serialize};
use std::{fs, io::{BufRead, Write}, path::{Path, PathBuf}};
pub use svale_core::link::Item;
use svale_core::{captions::Segment, link, meeting::{Kept, State}};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Recording { pub file: String, pub at_ms: u64, pub closed: bool, #[serde(default)] pub sent: bool, #[serde(default)] pub cleared: bool }

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Meeting {
    pub id: String,
    pub title: String,
    /// Milliseconds since 1970 when the meeting's own time began.
    pub began: u64,
    pub kept: Kept,
    #[serde(default)] pub agenda: Vec<Item>,
    #[serde(default)] pub item: Option<usize>,
    /// Names and places in this meeting that the captions should get right.
    #[serde(default)] pub words: Vec<String>,
    /// When it came to stand as it does.
    #[serde(default)] pub since: Option<u64>,
    /// The planned meeting that this is, and when that was to begin.
    #[serde(default)] pub plan: Option<i64>,
    #[serde(default)] pub at: Option<u64>,
    /// Nobody outside ever hears of it, and it is thrown away when it ends.
    #[serde(default)] pub practice: bool,
    #[serde(default)] pub recordings: Vec<Recording>,
    /// The server has the whole of an ended meeting: every line and recording.
    #[serde(default)] pub delivered: bool,
}

pub fn write_whole(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let beside = path.with_extension("new");
    let mut f = fs::File::create(&beside)?;
    f.write_all(bytes)?;
    f.sync_all()?;
    fs::rename(&beside, path)?;
    // The new name itself has to reach the disk too.
    #[cfg(unix)]
    if let Some(d) = path.parent() { fs::File::open(d)?.sync_all()?; }
    Ok(())
}

impl Meeting {
    pub fn ended(&self) -> bool { self.kept.want == State::Ended }
    pub fn to_send(&self) -> impl Iterator<Item = &Recording> { self.recordings.iter().filter(|r| r.closed && !r.sent) }

    /// As the server is told of it.  `lines` is how many there are.
    pub fn told(&self, state: Option<State>, lines: usize) -> link::Meeting {
        link::Meeting { id: self.id.clone(), title: self.title.clone(), began: self.began, state, agenda: self.agenda.clone(), item: self.item,
            files: self.recordings.iter().filter(|r| r.closed).map(|r| (r.file.clone(), r.at_ms)).collect(), open: self.recordings.iter().any(|r| !r.closed), lines, plan: self.plan }
    }
}

pub struct Store { pub dir: PathBuf }

impl Store {
    fn planned(&self) -> PathBuf { self.dir.join("plans.json") }
    /// The timetable as the server last told it, for when the server is away.
    /// The municipality's colour, as the server last said it.
    pub fn colour(&self) -> Option<String> { fs::read(self.dir.join("colour.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).flatten() }
    pub fn keep_colour(&self, c: &Option<String>) -> std::io::Result<()> { write_whole(&self.dir.join("colour.json"), &serde_json::to_vec(c)?) }
    pub fn plans(&self) -> Vec<link::Plan> { fs::read(self.planned()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default() }
    pub fn keep_plans(&self, all: &[link::Plan]) -> std::io::Result<()> { write_whole(&self.planned(), &serde_json::to_vec_pretty(all)?) }

    pub fn folder(&self, id: &str) -> PathBuf { self.dir.join("meetings").join(id) }

    pub fn save(&self, m: &Meeting) -> Result<(), String> {
        let dir = self.folder(&m.id);
        fs::create_dir_all(&dir).and_then(|_| write_whole(&dir.join("meeting.json"), &serde_json::to_vec_pretty(m).unwrap_or_default()))
            .map_err(|e| format!("The meeting can't be saved in {}: {e}.", dir.display()))
    }

    pub fn all(&self) -> Vec<Meeting> {
        let mut all: Vec<Meeting> = fs::read_dir(self.dir.join("meetings")).into_iter().flatten().flatten()
            .filter_map(|e| serde_json::from_slice(&fs::read(e.path().join("meeting.json")).ok()?).ok()).collect();
        all.sort_by_key(|m| m.began);
        all
    }

    pub fn add_line(&self, id: &str, s: &Segment) -> std::io::Result<()> {
        let mut f = fs::OpenOptions::new().create(true).append(true).open(self.folder(id).join("transcript.jsonl"))?;
        writeln!(f, "{}", serde_json::to_string(s)?)?;
        f.sync_data()
    }

    /// The transcript so far.  A line a power cut left half written is passed over.
    pub fn lines(&self, id: &str) -> Vec<Segment> {
        let Ok(f) = fs::File::open(self.folder(id).join("transcript.jsonl")) else { return Vec::new() };
        std::io::BufReader::new(f).lines().map_while(Result::ok).filter_map(|l| serde_json::from_str(&l).ok()).collect()
    }
}
