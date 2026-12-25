//! What an assistant uses to set Svale up and to help during a meeting: the
//! Model Context Protocol on stdin and stdout, passed on to the station as one
//! who can never put the room on air.
//!
//!   svale-mcp [--data DIR]
#[path = "../door.rs"]
#[allow(dead_code)]
mod door;
#[path = "../place.rs"]
mod place;

use serde_json::{json, Value};
use std::{io::{BufRead, BufReader, Write}, path::{Path, PathBuf}, process::{Command, Stdio}, time::{Duration, Instant}};

const HELP: &str = "Svale shows, captions and keeps an organisation's meetings: lectures, conferences, all-hands, councils. This computer is the one in the room.\n\
To set a room up: call `status` and `devices`, ask the person for the organisation's name, the cameras and the list of seats (microphone, name, title), then `read_setup`, change it, `save_setup`, and `check`. Go on until `check` says it is ready, then `prepare_meeting` with practice true so that they can try it.\n\
The server's address and key are entered by a person in Svale's window, under \"Rommet og tjeneren\". Do not ask for the key.\n\
You can never put the room on air. `ask_to_start` only asks the person in the room, who presses the button. During a closed session nothing can be done from here.";

fn tools() -> Value {
    let tool = |name: &str, about: &str, reads: bool, fields: Value, needed: &[&str]| json!({"name": name, "description": about, "inputSchema": {"type": "object", "properties": fields, "required": needed, "additionalProperties": false}, "annotations": {"readOnlyHint": reads, "destructiveHint": false, "openWorldHint": false}});
    let agenda = json!({"type": "array", "items": {"type": "string"}, "description": "The items' names in order, with their case numbers as written"});
    let words = json!({"type": "array", "items": {"type": "string"}, "description": "Names of people and places the captions should get right, one in each. Svale puts such a word in place of one that sounds the same. Write \"heard = right\" for a mistake that keeps coming back."});
    json!([
        tool("status", "How the room and the meeting stand now: on air or not, the agenda and which item it is on, who speaks, the server, and anything that is wrong.", true, json!({}), &[]),
        tool("check", "Check that everything a meeting needs is in place. Each thing that is not comes with what to do. The picture and the sound themselves are tested once a meeting is prepared: see `ready` in `status`.", true, json!({}), &[]),
        tool("devices", "The cameras and microphones found on this computer, with the text to use as `source` or `sound` in the setup. Network cameras are not found; they are written as rtsp:// addresses.", true, json!({}), &[]),
        tool("read_setup", "The room's setup, and a version to give back when it is saved.", true, json!({}), &[]),
        tool("save_setup", "Save the room's whole setup. It is refused whole if anything is wrong, with everything that is wrong and how to put it right. Not during a meeting.", false, json!({
            "version": {"type": "string", "description": "From read_setup"},
            "profile": {"type": "object", "required": ["name"], "properties": {
                "name": {"type": "string", "description": "The organisation's name, as the public reads it"},
                "sound": {"type": "string", "description": "\"default\", a source from `devices`, or an rtsp:// address"},
                "camera": {"type": "array", "items": {"type": "object", "required": ["id", "source"], "properties": {"id": {"type": "string", "description": "A name, such as \"Talerstol\""}, "source": {"type": "string"}, "control": {"type": ["string", "null"], "description": "VISCA over IP address and port of a camera that can turn, such as 192.168.1.20:52381"}, "wide_preset": {"type": ["integer", "null"], "description": "The preset that shows the whole room"}}}},
                "seat": {"type": "array", "items": {"type": "object", "required": ["mic_id", "speaker_name"], "properties": {"mic_id": {"type": "string"}, "speaker_name": {"type": "string"}, "title_or_party": {"type": "string"}, "ptz_camera_id": {"type": ["string", "null"]}, "ptz_preset_id": {"type": ["integer", "null"]}, "gain_offset_db": {"type": "number"}}}},
                "words": words, "logo": {"type": ["object", "null"]}, "slates": {"type": "object"}, "rules": {"type": "object"}, "lower_third": {"type": ["string", "null"]}}}}), &["version", "profile"]),
        tool("prepare_meeting", "Make the next meeting ready. Give a title, or choose one from the timetable with `plan`. Nothing is sent or recorded until the person in the room starts it.", false, json!({"title": {"type": "string"}, "agenda": agenda, "words": words, "plan": {"type": "integer", "description": "The id of a planned meeting, from `plans` in `status`. Its name, agenda and words are used where you give none"}, "practice": {"type": "boolean", "description": "A rehearsal that nobody outside can see and that is thrown away afterwards"}}), &[]),
        tool("change_agenda", "Put a new agenda in place of the old one. Items that keep their name keep their time.", false, json!({"agenda": agenda}), &["agenda"]),
        tool("meeting_words", "Put a new list of names and places for this meeting in place of the old one. Look through the agenda and its papers for them. Those that are the same in every meeting belong in the room's setup.", false, json!({"words": words}), &["words"]),
        tool("go_to_item", "Move the meeting to an agenda item. The public sees which item it is on, and the recording is marked.", false, json!({"to": {"description": "\"next\", \"previous\", or the item's number counted from 1", "anyOf": [{"type": "integer"}, {"type": "string", "enum": ["next", "previous"]}]}, "from": {"type": ["integer", "null"], "description": "The item you believe it is on. If somebody has moved it meanwhile, nothing happens."}}), &["to"]),
        tool("ask_to_start", "Ask the person in the room to start, or to go on after a recess. A question appears in their window; only they can answer it.", false, json!({}), &[]),
        tool("take_recess", "Put the room in recess: the public sees the recess picture and hears nothing.", false, json!({}), &[]),
        tool("captions", "The latest lines of what was said, with who said it.", true, json!({"last": {"type": "integer", "minimum": 1, "maximum": 200}}), &[]),
    ])
}

/// The line to the station, which is started when it is not running.
struct Station { dir: PathBuf, line: Option<(BufReader<door::Line>, door::Line)>, n: u64 }
impl Station {
    fn connect(&mut self) -> Result<(), String> {
        let mut asked = false;
        let end = Instant::now() + Duration::from_secs(10);
        loop {
            if let Ok((read, mut write)) = door::connect(&self.dir) {
                write.write_all(b"{\"id\":0,\"cmd\":\"hello\",\"who\":\"assistant\"}\n").map_err(|e| e.to_string())?;
                self.line = Some((BufReader::new(read), write));
                // Nothing is asked before the station knows who is asking.
                return self.answer(0).map(|_| ());
            }
            if !std::mem::replace(&mut asked, true) { start(&self.dir)? }
            if Instant::now() > end { return Err("Svale's station does not answer.".into()) }
            std::thread::sleep(Duration::from_millis(100));
        }
    }
    fn answer(&mut self, id: u64) -> Result<Value, String> {
        let Some((read, _)) = &mut self.line else { return Err("not connected".into()) };
        let mut text = String::new();
        loop {
            text.clear();
            if read.read_line(&mut text).unwrap_or(0) == 0 { self.line = None; return Err("Svale's station went away. Ask again.".into()) }
            let Ok(v) = serde_json::from_str::<Value>(&text) else { continue };
            if v["id"] != id { continue }
            return if v["ok"] == true { Ok(v["result"].clone()) } else { Err(v["error"].as_str().unwrap_or("It was refused.").into()) };
        }
    }
    fn ask(&mut self, mut what: Value) -> Result<Value, String> {
        if self.line.is_none() { self.connect()? }
        self.n += 1;
        what["id"] = self.n.into();
        let sent = self.line.as_mut().is_some_and(|(_, w)| w.write_all(format!("{what}\n").as_bytes()).is_ok());
        if !sent {
            // It was started again since the last question, and has not heard this one.
            self.connect()?;
            if let Some((_, w)) = &mut self.line { w.write_all(format!("{what}\n").as_bytes()).map_err(|e| e.to_string())? }
        }
        self.answer(self.n)
    }
}
fn beside(name: &str) -> PathBuf { std::env::current_exe().unwrap_or_default().with_file_name(format!("{name}{}", std::env::consts::EXE_SUFFIX)) }
fn start(dir: &Path) -> Result<(), String> {
    let program = beside("svale-service");
    let mut c = Command::new(&program);
    c.arg("--data").arg(dir).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    // It goes on when the assistant is gone.
    #[cfg(unix)]
    { use std::os::unix::process::CommandExt; c.process_group(0); }
    c.spawn().map(|_| ()).map_err(|e| format!("{} can't be started: {e}", program.display()))
}

fn call(s: &mut Station, tool: &str, a: &Value) -> Result<Value, String> {
    match tool {
        "status" => {
            let mut v = s.ask(json!({"cmd": "state"}))?;
            // The words have a tool of their own.
            if let Some(o) = v.as_object_mut() { for k in ["lines", "saying", "encoder"] { o.remove(k); } }
            Ok(v)
        }
        "check" => s.ask(json!({"cmd": "check"})),
        "devices" => {
            let out = Command::new(beside("svale-media")).arg("--devices").stdin(Stdio::null()).output().map_err(|e| e.to_string())?;
            serde_json::from_slice(&out.stdout).map_err(|_| "The devices can't be listed. Run `check` to see what is missing.".into())
        }
        "read_setup" => s.ask(json!({"cmd": "profile"})),
        "save_setup" => s.ask(json!({"cmd": "save_profile", "profile": a["profile"], "version": a["version"]})),
        "prepare_meeting" => s.ask(json!({"cmd": "new", "title": a["title"], "agenda": a["agenda"], "words": a["words"], "plan": a["plan"], "practice": a["practice"]})),
        "change_agenda" => s.ask(json!({"cmd": "agenda", "agenda": a["agenda"]})),
        "meeting_words" => s.ask(json!({"cmd": "words", "words": a["words"]})),
        "go_to_item" => { let mut v = json!({"cmd": "item", "to": a["to"]}); if let Some(f) = a.get("from") { v["from"] = f.clone() } s.ask(v) }
        "ask_to_start" => s.ask(json!({"cmd": "go", "to": "active"})),
        "take_recess" => s.ask(json!({"cmd": "go", "to": "recess"})),
        "captions" => {
            let v = s.ask(json!({"cmd": "state"}))?;
            let all = v["lines"].as_array().cloned().unwrap_or_default();
            Ok(json!({"lines": all[all.len().saturating_sub(a["last"].as_u64().unwrap_or(30) as usize)..], "in_all": v["line_count"]}))
        }
        _ => Err(format!("There is no tool \"{tool}\".")),
    }
}

/// What is answered to one message; nothing to a notice.
fn answer(s: &mut Station, m: &Value) -> Option<Value> {
    let id = m.get("id")?;
    let result = match m["method"].as_str()? {
        "initialize" => {
            let asked = m["params"]["protocolVersion"].as_str().unwrap_or_default();
            let ours = ["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];
            json!({"protocolVersion": if ours.contains(&asked) { asked } else { ours[0] }, "capabilities": {"tools": {}}, "serverInfo": {"name": "svale", "version": env!("CARGO_PKG_VERSION")}, "instructions": HELP})
        }
        "ping" => json!({}),
        "tools/list" => json!({"tools": tools()}),
        "tools/call" => {
            let p = &m["params"];
            let (text, bad) = match call(s, p["name"].as_str().unwrap_or_default(), &p["arguments"]) { Ok(v) => (if v.is_null() { "Done.".into() } else { v.to_string() }, false), Err(e) => (e, true) };
            json!({"content": [{"type": "text", "text": text}], "isError": bad})
        }
        other => return Some(json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32601, "message": format!("{other} is not known here")}})),
    };
    Some(json!({"jsonrpc": "2.0", "id": id, "result": result}))
}

fn main() {
    let dir = std::env::args().skip_while(|a| a != "--data").nth(1).map_or_else(place::data, PathBuf::from);
    let mut station = Station { dir, line: None, n: 0 };
    for l in std::io::stdin().lock().lines().map_while(Result::ok).filter(|l| !l.trim().is_empty()) {
        let said = match serde_json::from_str::<Value>(&l) { Ok(m) => answer(&mut station, &m), Err(_) => Some(json!({"jsonrpc": "2.0", "id": null, "error": {"code": -32700, "message": "That is not JSON"}})) };
        if let Some(v) = said { let mut out = std::io::stdout().lock(); if writeln!(out, "{v}").and_then(|()| out.flush()).is_err() { return } }
    }
}
