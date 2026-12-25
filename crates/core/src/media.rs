//! What the station and the media helper say to each other: one JSON object
//! per line, commands on the helper's input and events on its output.
use crate::meeting::Mode;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Setup {
    pub cameras: Vec<Source>,
    /// Where the sound comes from: `default`, `test`, or an address.
    pub sound: String,
    /// The folder recordings are written to.
    pub recordings: PathBuf,
    /// Begins the recordings' names.
    pub meeting: String,
    #[serde(default)] pub logo: Option<Logo>,
    #[serde(default)] pub recess: Option<PathBuf>,
    #[serde(default)] pub closed: Option<PathBuf>,
    #[serde(default)] pub server: Option<Server>,
    #[serde(default = "bitrate")] pub kbit: u32,
    /// The meeting's time when this helper starts; every time it gives counts from the meeting's beginning.
    #[serde(default)] pub base_ms: u64,
    /// Behind the words of a slate, `#RRGGBB`; Svale's own without it.
    #[serde(default)] pub colour: Option<String>,
}
fn bitrate() -> u32 { 3000 }

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Source { pub id: String, pub source: String }
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Logo { pub file: PathBuf, pub x: i32, pub y: i32, pub opacity: f64 }

/// Where the stream goes.  Given on standard input, never as an argument,
/// so that the passphrase is not in the list of running programs.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct Server { pub address: String, pub stream_id: String, pub passphrase: String }
impl std::fmt::Debug for Server {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { write!(f, "Server({})", self.address) }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "do", rename_all = "snake_case")]
pub enum Do {
    /// Always the first.
    Open(Box<Setup>),
    Mode { n: u64, mode: Mode },
    /// Before the meeting: show this computer, and nobody else, what the camera
    /// sees and how loud it is.  Any change of mode ends it.
    Look { on: bool },
    Camera { id: String },
    /// The banner as SVG; empty takes it away.
    Banner { svg: String },
    Gain { db: f64 },
    /// Where the stream goes from now on; nothing stops it.
    Server { to: Option<Server> },
    Quit,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "ev", rename_all = "snake_case")]
pub enum Event {
    Ready { encoder: String },
    /// The command is carried out: the files are closed and the stream has stopped, if it asked for that.
    Done { n: u64 },
    FileBegun { path: PathBuf, at_ms: u64 },
    /// `whole` is false when it could not be finished as it should; it still plays.
    FileClosed { path: PathBuf, whole: bool },
    /// Sound for the speech engine: 16 kHz, one channel, 16 bits, in base64.  Only while on air.
    Sound { at_ms: u64, pcm: String },
    Preview { jpeg: String },
    /// How loud it is, in dBFS: as it came in, and as the engine hears it.
    Level { input: f64, speech: f64 },
    Server { up: bool },
    Camera { id: String, up: bool },
    Microphone { up: bool },
    /// Something a person may have to look at.
    Trouble { what: String },
}

pub fn encode(bytes: &[u8]) -> String { use base64::Engine; base64::engine::general_purpose::STANDARD.encode(bytes) }
pub fn decode(text: &str) -> Option<Vec<u8>> { use base64::Engine; base64::engine::general_purpose::STANDARD.decode(text).ok() }

/// What the server's packager says: a line of JSON, and after it as many
/// bytes as the line tells.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "ev", rename_all = "snake_case")]
pub enum Packed {
    Listening,
    /// The beginning that all the parts after it need.
    Header { bytes: usize },
    /// Half a second or so.  `first` begins a segment, at a keyframe.
    Part { at_ms: u64, ms: u64, first: bool, bytes: usize },
    /// The chamber stopped sending; the next one begins anew.
    Ended { why: String },
}
