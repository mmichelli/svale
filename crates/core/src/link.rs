//! What a chamber and the server say to each other, over the connection the
//! chamber opens to `/v1/agent/connect`.
use crate::{captions::Segment, meeting::State};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Item { pub title: String, #[serde(default)] pub at_ms: Option<u64> }

/// A meeting as the chamber has it.  Sent whole whenever it changes, so that
/// nothing depends on a message that was lost.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Meeting {
    pub id: String,
    pub title: String,
    pub began: u64,
    /// The state that is confirmed; none while it changes.
    pub state: Option<State>,
    pub agenda: Vec<Item>,
    /// The item the meeting is on, counted from 1.
    #[serde(default)] pub item: Option<usize>,
    /// The recordings that are finished, and where each begins.
    pub files: Vec<(String, u64)>,
    /// Whether a recording is still being written, or its helper is starting again.
    pub open: bool,
    pub lines: usize,
    /// The planned meeting that this is, when the clerk chose one.
    #[serde(default)] pub plan: Option<i64>,
}

/// A meeting in the organisation's timetable.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Plan { pub id: i64, pub title: String, pub at: u64, #[serde(default)] pub room: String, #[serde(default)] pub agenda: Vec<String>, #[serde(default)] pub words: Vec<String> }

/// What has become of the last meeting since it ended.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct After {
    pub meeting: String,
    /// Its name in the server's addresses.
    pub id: String,
    /// Whether the video is made, and whether the public has it.
    pub made: bool, pub out: bool,
    /// Whether somebody has approved the captions, and how many days are left to do it.
    pub checked: bool, #[serde(default)] pub days: Option<i64>,
    #[serde(default)] pub withdrawn: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "t", rename_all = "snake_case")]
pub enum FromChamber {
    Meeting(Meeting),
    /// Lines from number `from` on.
    Lines { meeting: String, from: usize, lines: Vec<Segment> },
    Saying { meeting: String, line: Segment },
    Answer { id: u64, ok: bool, #[serde(default)] error: String, #[serde(default)] offered: bool, #[serde(default)] item: Option<usize> },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "t", rename_all = "snake_case")]
pub enum FromServer {
    /// How many lines of this meeting the server has, and which recordings.
    Have { meeting: String, lines: usize, files: Vec<String> },
    /// Where the picture goes.
    Stream { meeting: String, port: u16, passphrase: String },
    /// How many are watching.
    Viewers { count: usize },
    /// The next meetings in the timetable, all of them each time.
    Plans { plans: Vec<Plan> },
    After(After),
    /// The colour of the organisation's pages, dark enough for white words on it; none for Svale's own.
    Colour { colour: Option<String> },
    /// Something an outside system asks of the chamber: a command as a window
    /// gives it.  It never counts as the clerk's.
    Ask { id: u64, what: serde_json::Value },
}
