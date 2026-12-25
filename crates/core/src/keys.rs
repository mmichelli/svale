//! Everything a window can be asked to do, by name, and the keys that ask for it.
//!
//! One list ([`ACTIONS`]) is behind the bar of buttons, the list of
//! everything that can be done, and the file with the clerk's own keys, on
//! every system.  The file is written as in VS Code: later lines win, and a
//! `-` before a command lets go of a key.
//!
//! ```json
//! [ { "key": "f9", "command": "recess" },
//!   { "key": "ctrl+k ctrl+t", "command": "speaker" },
//!   { "key": "pagedown", "command": "-next" } ]
//! ```

use crate::words::{fill, t};
use serde_json::Value;
use std::{fmt, path::Path};

/// The clerk's own keys, beside the window's other settings.
pub const FILE: &str = "keymap.json";

/// One thing the window can do.  `keys` are its own keys; `mod` is Ctrl, or Cmd on a Mac.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Action { pub id: &'static str, pub title: &'static str, pub keys: &'static str }

const fn action(id: &'static str, title: &'static str, keys: &'static str) -> Action { Action { id, title, keys } }

pub const ACTIONS: &[Action] = &[
    action("palette", "Show all commands", "mod+shift+p"),
    // What the public gets.  The three keys stay the same all through a meeting.
    action("live", "Start the broadcast, or go on with it", "mod+1"),
    action("recess", "Take a recess", "mod+2"),
    action("closed", "Closed session", "mod+3"),
    // Page Down and Page Up are also what a presenter's clicker sends.
    action("next", "Next item", "pagedown"),
    action("previous", "Go back one item", "pageup"),
    action("undo", "Undo the change of item", "mod+z"),
    action("item", "Go to an item", "mod+g"),
    action("speaker", "Choose who is speaking", "mod+t"),
    action("agenda", "Change the agenda", "mod+e"),
    action("end", "End the meeting, or drop one that has not begun", ""),
    action("new", "Get ready", "mod+enter"),
    action("practise", "Practise", ""),
    action("check", "Check that everything is ready", "f5"),
    action("setup", "Room and server", "mod+,"),
    action("setup-seats", "Seats", ""),
    action("setup-words", "Word list", ""),
    action("setup-server", "Choose the server", ""),
    action("colours", "Use the computer's colours, or Svale's own", ""),
    action("bigger", "Larger text", "mod++"),
    action("smaller", "Smaller text", "mod+-"),
    action("language", "Norwegian or English", ""),
    action("keymap", "Change the shortcuts", ""),
    // Ctrl+Q is how Linux desktops quit; the Mac has Cmd+Q and Windows Alt+F4 of their own.
    action("quit", "Close the window", if cfg!(target_os = "linux") { "mod+q" } else { "" }),
];

/// Whether an action has anything to do now.  `state` is what the station last said, so that
/// every window offers the same.
pub fn can(id: &str, state: &Value) -> bool {
    let meeting = &state["meeting"];
    let wanted = meeting["wanted"].as_str().unwrap_or("ended");
    let (under_way, known) = (wanted != "ended", state["organisation"].is_string());
    let items = meeting["agenda"].as_array().map_or(0, Vec::len) as u64;
    let item = meeting["item"].as_u64().unwrap_or(0);
    match id {
        "live" => under_way && wanted != "active",
        "recess" => matches!(wanted, "active" | "closed"),
        "closed" => under_way && wanted != "closed",
        "next" => under_way && item < items,
        "previous" => under_way && item > 1,
        "item" | "undo" => under_way && items > 0,
        // Somebody without a seat can speak too.
        "speaker" | "agenda" | "end" => under_way,
        "new" | "practise" => known && !under_way,
        "check" => !under_way,
        _ => true,
    }
}

/// What the file holds when it is first opened.
pub const EXAMPLE: &str = "// Your own keys for Svale.  Later lines win; a \"-\" before a command lets go of its key.\n// The commands:\n//   COMMANDS\n[\n  // { \"key\": \"f9\", \"command\": \"recess\" },\n  // { \"key\": \"pagedown\", \"command\": \"-next\" }\n]\n";

/// Make the file with its explanation, unless there is one.
pub fn make_file(path: &Path) -> std::io::Result<()> {
    if path.exists() { return Ok(()) }
    if let Some(dir) = path.parent() { std::fs::create_dir_all(dir)? }
    std::fs::write(path, EXAMPLE.replace("COMMANDS", &ACTIONS.iter().map(|a| a.id).collect::<Vec<_>>().join(", ")))
}

/// A key with what is held down with it.  `name` is the letter or sign, or a
/// word such as `enter`, `space`, `escape`, `f9`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct Key { pub ctrl: bool, pub alt: bool, pub shift: bool, pub cmd: bool, pub name: String }

const NAMES: &[&str] = &["enter", "space", "tab", "escape", "backspace", "delete", "up", "down", "left", "right", "home", "end", "pageup", "pagedown",
    "f1", "f2", "f3", "f4", "f5", "f6", "f7", "f8", "f9", "f10", "f11", "f12"];

const SHIFT: &str = "Shift";

impl Key {
    /// `ctrl+shift+p`, in any order.  None when there is no such key.
    pub fn parse(text: &str, mac: bool) -> Option<Key> {
        let text = text.trim().to_lowercase();
        // The sign "+" is a key too: "ctrl++".
        let (held, name) = match text.strip_suffix("++") { Some(held) => (held, "+"), None => text.rsplit_once('+').unwrap_or(("", &text)) };
        let mut key = Key::default();
        for h in held.split('+').filter(|h| !h.is_empty()) {
            match h.trim() {
                "ctrl" | "control" => key.ctrl = true,
                "alt" | "option" => key.alt = true,
                "shift" => key.shift = true,
                "cmd" | "meta" | "super" | "win" => key.cmd = true,
                "mod" if mac => key.cmd = true,
                "mod" => key.ctrl = true,
                _ => return None,
            }
        }
        let name = match name.trim() { "esc" => "escape", "return" => "enter", "del" => "delete", other => other };
        if name.chars().count() != 1 && !NAMES.contains(&name) { return None }
        key.name = name.into();
        Some(key)
    }

    /// Whether the key types or moves something when an action does not take it.
    fn types(&self) -> bool {
        let alone = self.name.len() > 1 && self.name.starts_with('f') || matches!(self.name.as_str(), "pageup" | "pagedown");
        !self.ctrl && !self.alt && !self.cmd && !alone
    }

    /// As the buttons show it: `Ctrl Shift P`, or `⇧⌘P` on a Mac.
    fn shown(&self, mac: bool) -> String {
        let mut name = self.name.clone();
        if let Some(first) = name.get_mut(0..1) { first.make_ascii_uppercase() }
        // A Mac's keyboard calls it Return.
        if mac && name == "Enter" { name = "Return".into() }
        match name.as_str() { "Space" => name = t("Space"), "Pagedown" => name = "Page Down".into(), "Pageup" => name = "Page Up".into(), _ => {} }
        let signs = if mac {
            [(self.ctrl, "\u{2303}"), (self.alt, "\u{2325}"), (self.shift, "\u{21e7}"), (self.cmd, "\u{2318}")]
        } else {
            [(self.ctrl, "Ctrl"), (self.alt, "Alt"), (self.cmd, "Super"), (self.shift, SHIFT)]
        };
        let mut parts: Vec<&str> = signs.iter().filter(|(held, _)| *held).map(|(_, sign)| *sign).collect();
        parts.push(&name);
        parts.join(if mac { "" } else { " " })
    }
}

impl fmt::Display for Key {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        for (on, name) in [(self.ctrl, "ctrl+"), (self.alt, "alt+"), (self.shift, "shift+"), (self.cmd, "cmd+")] { if on { f.write_str(name)? } }
        f.write_str(&self.name)
    }
}

/// What a key press comes to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Press {
    Run(&'static str),
    /// The first of two keys: the next one decides.
    Wait,
    /// The second key belonged to nothing.  It is used up.
    Broken,
    /// No action's key: it goes where it would have gone.
    Nothing,
}

/// One or two keys, and the action they run.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Binding { keys: Vec<Key>, id: &'static str }

#[derive(Debug, Clone, Default)]
pub struct Keymap { bindings: Vec<Binding>, mac: bool, first: Option<Key> }

#[derive(serde::Deserialize)]
struct Line { key: String, command: String }

impl Keymap {
    /// The app's own keys, changed by the user's file.  Also what was wrong in the file, to be shown.
    pub fn read(text: &str, mac: bool) -> (Keymap, Vec<String>) {
        let own = ACTIONS.iter().filter(|a| !a.keys.is_empty()).filter_map(|a| Some(Binding { keys: vec![Key::parse(a.keys, mac)?], id: a.id }));
        let mut map = Keymap { bindings: own.collect(), mac, first: None };
        let mut wrong = vec![];
        let plain = without_comments(text);
        if plain.trim().is_empty() { return (map, wrong) }
        let lines: Vec<Line> = match serde_json::from_str(&plain) { Ok(l) => l, Err(e) => return (map, vec![fill("The file with your shortcuts has a mistake in it, so Svale's own are used. ({})", &[&e])]) };
        for line in lines {
            if let Err(why) = map.add(&line) { wrong.push(why) }
        }
        (map, wrong)
    }

    pub fn load(file: &Path, mac: bool) -> (Keymap, Vec<String>) { Keymap::read(&std::fs::read_to_string(file).unwrap_or_default(), mac) }

    fn add(&mut self, line: &Line) -> Result<(), String> {
        let keys: Vec<Key> = line.key.split_whitespace().map(|k| Key::parse(k, self.mac).ok_or_else(|| fill("There is no key \"{}\"", &[&k]))).collect::<Result<_, _>>()?;
        let (gone, id) = match line.command.strip_prefix('-') { Some(id) => (true, id), None => (false, line.command.as_str()) };
        let Some(action) = ACTIONS.iter().find(|a| a.id == id) else { return Err(fill("There is no command \"{}\"", &[&id])) };
        if gone { self.bindings.retain(|b| b.keys != keys || b.id != action.id); return Ok(()) }
        let Some(first) = keys.first().filter(|_| keys.len() <= 2) else { return Err(fill("\"{}\" has to be one key, or two in a row", &[&line.key])) };
        if first.types() { return Err(fill("\"{}\" alone is for typing: hold Ctrl, Alt, or Cmd with it", &[&first])) }
        // A key has one meaning: a first key of two is not also a key of its own.
        self.bindings.retain(|b| !b.keys.starts_with(&keys) && !keys.starts_with(&b.keys));
        self.bindings.push(Binding { keys, id: action.id });
        Ok(())
    }

    /// Whether the first of two keys was pressed, so that the next one is the keymap's.
    pub fn waits(&self) -> bool { self.first.is_some() }

    pub fn press(&mut self, key: &Key) -> Press {
        if let Some(first) = self.first.take() {
            let second = self.bindings.iter().find(|b| matches!(b.keys.as_slice(), [one, two] if *one == first && two == key));
            return second.map_or(Press::Broken, |b| Press::Run(b.id));
        }
        let Some(binding) = self.bindings.iter().find(|b| b.keys[0] == *key) else { return Press::Nothing };
        if binding.keys.len() == 1 { return Press::Run(binding.id) }
        self.first = Some(key.clone());
        Press::Wait
    }

    /// The keys for an action as its button shows them; the user's own come first.  Empty without any.
    pub fn shown(&self, id: &str) -> String {
        self.bindings.iter().rev().find(|b| b.id == id).map(|b| b.keys.iter().map(|k| k.shown(self.mac)).collect::<Vec<_>>().join(" ")).unwrap_or_default()
    }

    /// Every key and its action, for an app that looks them up itself.
    pub fn all(&self) -> impl Iterator<Item = (String, &'static str)> + '_ {
        self.bindings.iter().map(|b| (b.keys.iter().map(Key::to_string).collect::<Vec<_>>().join(" "), b.id))
    }
}

/// JSON as people write it in VS Code: comments, and a comma after the last line.
fn without_comments(text: &str) -> String {
    let (mut out, mut rest, mut quoted) = (String::with_capacity(text.len()), text, false);
    while let Some(c) = rest.chars().next() {
        if !quoted && rest.starts_with("//") { rest = &rest[rest.find('\n').unwrap_or(rest.len())..]; continue }
        if !quoted && rest.starts_with("/*") { rest = rest.find("*/").map_or("", |end| &rest[end + 2..]); continue }
        let taken = if quoted && c == '\\' { rest.chars().take(2).map(char::len_utf8).sum() } else { c.len_utf8() };
        if c == '"' { quoted = !quoted }
        if !quoted && matches!(c, ']' | '}') {
            let end = out.trim_end().len();
            if out[..end].ends_with(',') { out.truncate(end - 1) }
        }
        out.push_str(&rest[..taken]);
        rest = &rest[taken..];
    }
    out
}

/// How well what was typed fits a title, or None: whole words before starts
/// of words, and those before letters that only come in the right order.
pub fn fit(typed: &str, title: &str) -> Option<u32> {
    let title = title.to_lowercase();
    if title.contains(typed) { return Some(if title.starts_with(typed) { 0 } else { 1 }) }
    if typed.split_whitespace().all(|t| title.split_whitespace().any(|w| w.starts_with(t))) { return Some(2) }
    let first: String = title.split_whitespace().filter_map(|w| w.chars().next()).collect();
    first.contains(typed).then_some(3)
}

/// The actions listed for what was typed, best first.
pub fn find(typed: &str) -> Vec<(u32, &'static Action)> { find_as(typed, &t) }

/// The same, where `said` gives an action's name in the clerk's language.  The English name is
/// known too, and so is its id, as the file with the keys names it.
fn find_as(typed: &str, said: &dyn Fn(&str) -> String) -> Vec<(u32, &'static Action)> {
    let typed = typed.trim().to_lowercase();
    let names = |a: &Action| [said(a.title), a.title.to_string(), a.id.replace('-', " ")];
    let mut found: Vec<(u32, &Action)> = ACTIONS.iter().filter(|a| a.id != "palette").filter_map(|a| Some((names(a).iter().filter_map(|name| fit(&typed, name)).min()?, a))).collect();
    found.sort_by_key(|(how, _)| *how);
    found
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn key(s: &str) -> Key { Key::parse(s, false).unwrap() }
    fn map(json: &str) -> Keymap { Keymap::read(json, false).0 }
    fn offered(state: Value) -> Vec<&'static str> { ACTIONS.iter().map(|a| a.id).filter(|id| can(id, &state)).filter(|id| !can(id, &Value::Null)).collect() }

    #[test]
    fn every_action_has_a_name_of_its_own_and_keys_nobody_else_has() {
        for mac in [false, true] {
            let mut seen = vec![];
            for a in ACTIONS {
                assert_eq!(ACTIONS.iter().filter(|b| b.id == a.id || b.title == a.title).count(), 1, "{}", a.id);
                if a.keys.is_empty() { continue }
                let k = Key::parse(a.keys, mac).unwrap_or_else(|| panic!("{}", a.keys));
                assert!(!k.types() && !seen.contains(&k), "{}", a.keys);
                seen.push(k);
            }
        }
    }

    #[test]
    fn only_what_can_be_done_now_is_offered() {
        let room = |wanted: &str, item: Option<u64>| json!({"organisation": "Svaledal", "seats": [{}], "meeting": {"wanted": wanted, "agenda": [1, 2], "item": item}});
        assert_eq!(offered(json!({"organisation": "Svaledal"})), ["new", "practise"]);
        assert_eq!(offered(room("ended", None)), ["new", "practise"]);
        assert_eq!(offered(room("idle", None)), ["live", "closed", "next", "undo", "item", "speaker", "agenda", "end"]);
        assert_eq!(offered(room("active", Some(1))), ["recess", "closed", "next", "undo", "item", "speaker", "agenda", "end"]);
        assert_eq!(offered(room("recess", Some(2))), ["live", "closed", "previous", "undo", "item", "speaker", "agenda", "end"]);
        assert_eq!(offered(room("closed", Some(2))), ["live", "recess", "previous", "undo", "item", "speaker", "agenda", "end"]);
        assert!(can("check", &Value::Null) && !can("check", &room("active", None)));
    }

    #[test]
    fn keys_do_what_they_say_and_the_clerks_own_win() {
        let mut m = map("");
        assert_eq!(m.press(&key("ctrl+2")), Press::Run("recess"));
        assert_eq!(m.press(&key("pagedown")), Press::Run("next"));
        assert_eq!(m.press(&key("ctrl+j")), Press::Nothing);
        assert_eq!((m.shown("palette").as_str(), m.shown("end").as_str()), ("Ctrl Shift P", ""));
        let mut m = map(r#"[ {"key": "f9", "command": "recess"}, /* two */ {"key": "ctrl+k ctrl+t", "command": "speaker"}, {"key": "pagedown", "command": "-next"}, ] // end"#);
        assert_eq!((m.shown("recess").as_str(), m.shown("speaker").as_str()), ("F9", "Ctrl K Ctrl T"));
        assert_eq!(m.press(&key("pagedown")), Press::Nothing);
        assert_eq!((m.press(&key("ctrl+k")), m.press(&key("ctrl+t"))), (Press::Wait, Press::Run("speaker")));
        assert_eq!((m.press(&key("ctrl+k")), m.press(&key("x"))), (Press::Wait, Press::Broken));
    }

    #[test]
    fn a_mistake_in_the_file_is_told_and_the_rest_works() {
        let (mut m, wrong) = Keymap::read(r#"[{"key": "n", "command": "next"}, {"key": "ctrl+banana", "command": "next"}, {"key": "f8", "command": "dance"}, {"key": "f9", "command": "next"}]"#, false);
        assert_eq!(wrong.len(), 3, "{wrong:?}");
        assert_eq!((m.press(&key("n")), m.press(&key("f9"))), (Press::Nothing, Press::Run("next")));
        let (mut m, wrong) = Keymap::read("[{", false);
        assert_eq!((wrong.len(), m.press(&key("ctrl+1"))), (1, Press::Run("live")));
    }

    #[test]
    fn the_file_explains_itself_and_changes_nothing() {
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("new").join(FILE);
        make_file(&f).unwrap();
        let text = std::fs::read_to_string(&f).unwrap();
        assert!(ACTIONS.iter().all(|a| text.contains(a.id)), "{text}");
        let (m, wrong) = Keymap::load(&f, false);
        assert!(wrong.is_empty() && m.shown("next") == map("").shown("next"), "{wrong:?}");
        std::fs::write(&f, "[]").unwrap(); make_file(&f).unwrap();
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "[]", "the clerk's own file is left alone");
    }

    #[test]
    fn mac_keys_show_as_on_a_mac() { assert_eq!(Keymap::read("", true).0.shown("palette"), "\u{21e7}\u{2318}P") }

    #[test]
    fn an_action_is_found_by_either_language_its_first_letters_and_its_id() {
        let said = |title: &str| match title { "Take a recess" => "Ta pause".to_string(), other => other.to_string() };
        let ids = |q: &str| find_as(q, &said).iter().map(|(_, a)| a.id).collect::<Vec<_>>();
        assert_eq!(ids("").len(), ACTIONS.len() - 1, "everything but the list itself");
        for q in ["pau", "rec", "tp", "take a"] { assert_eq!(ids(q)[0], "recess", "{q}") }
        assert_eq!(ids("setup se")[0], "setup-seats");
        assert!(ids("qqq").is_empty());
    }
}
