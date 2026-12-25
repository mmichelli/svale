//! What the station and the speech engine say to each other: one JSON object
//! per line.  Each piece of speech is `heard`, and answered in order with one
//! `segment` or `nothing`.
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "do", rename_all = "snake_case")]
pub enum Do {
    /// 16 kHz, one channel, 16 bits, in base64.
    Sound { at_ms: u64, pcm: String },
    /// The room went off air: finish what was heard, and join nothing across this.
    Break,
    /// Finish what was heard, say `done` and end.
    Stop,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "ev", rename_all = "snake_case")]
pub enum Event {
    Ready { model: String },
    Heard { id: u64, start_ms: u64, end_ms: u64 },
    Segment { id: u64, start_ms: u64, end_ms: u64, text: String },
    Nothing { id: u64 },
    /// The words so far of a turn still being said.
    Saying { start_ms: u64, end_ms: u64, text: String },
    /// How far behind the room the transcript is.
    Behind { ms: u64 },
    Done,
    Trouble { what: String },
}
