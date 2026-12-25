//! An organisation's profile: `profile.toml` and the pictures beside it.
//! One that does not read, or that asks for something impossible, is refused
//! whole, with everything that is wrong said at once and how to put it right.
use serde::{Deserialize, Serialize};
use std::{collections::HashSet, path::{Component, Path, PathBuf}};

pub const FILE: &str = "profile.toml";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Profile {
    /// The organisation's name, as the public reads it.
    pub name: String,
    #[serde(default)] pub logo: Option<Logo>,
    #[serde(default)] pub slates: Slates,
    /// The banner with `{{SPEAKER_NAME}}` and `{{PARTY_OR_TITLE}}`; Svale's own without it.
    #[serde(default)] pub lower_third: Option<PathBuf>,
    #[serde(default)] pub rules: Rules,
    /// Where the mixer's sound comes in: `default`, a device's name, or an address.
    #[serde(default = "usual")] pub sound: String,
    /// Names and places the captions should get right; see `hearing`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")] pub words: Vec<String>,
    #[serde(default, rename = "camera")] pub cameras: Vec<Camera>,
    #[serde(default, rename = "seat")] pub seats: Vec<Seat>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Logo {
    pub file: PathBuf,
    #[serde(default = "margin")] pub x: i32,
    #[serde(default = "margin")] pub y: i32,
    #[serde(default = "one")] pub opacity: f64,
}
fn usual() -> String { "default".into() }
fn margin() -> i32 { 40 }
fn one() -> f64 { 1.0 }

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Slates {
    #[serde(default)] pub recess: Option<PathBuf>,
    #[serde(default)] pub closed_session: Option<PathBuf>,
    #[serde(default)] pub intro: Option<PathBuf>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Rules {
    pub natural_pause_timeout_ms: u64,
    pub long_pause_marker_threshold_ms: u64,
    pub wide_shot_fallback_ms: u64,
}
impl Default for Rules {
    fn default() -> Rules { Rules { natural_pause_timeout_ms: 2000, long_pause_marker_threshold_ms: 10_000, wide_shot_fallback_ms: 8000 } }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Camera {
    pub id: String,
    /// Where its picture comes from, such as `/dev/video0`, `rtsp://…` or `test`.
    pub source: String,
    /// Its VISCA address, `host:port`; a camera without one stands still.
    #[serde(default)] pub control: Option<String>,
    /// The preset that shows the whole room.
    #[serde(default)] pub wide_preset: Option<u8>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Seat {
    pub mic_id: String,
    pub speaker_name: String,
    #[serde(default)] pub title_or_party: String,
    #[serde(default)] pub ptz_camera_id: Option<String>,
    #[serde(default)] pub ptz_preset_id: Option<u8>,
    #[serde(default)] pub gain_offset_db: f64,
}

/// One thing that is wrong: where, and what to do about it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Problem { pub at: String, pub fix: String }

impl Profile {
    /// The profile in `folder`, or everything that is wrong with it.
    pub fn read(folder: &Path) -> Result<Profile, Vec<Problem>> {
        let one = |fix: String| vec![Problem { at: FILE.into(), fix }];
        if !folder.join(FILE).exists() { return Err(vec![Problem { at: String::new(), fix: "The room is not set up yet.".into() }]) }
        let text = std::fs::read_to_string(folder.join(FILE)).map_err(|e| one(format!("{} can't be read: {e}.", folder.join(FILE).display())))?;
        let profile: Profile = toml::from_str(&text).map_err(|e| one(e.to_string().trim().to_string()))?;
        let wrong = profile.wrong(folder);
        if wrong.is_empty() { Ok(profile) } else { Err(wrong) }
    }

    /// The profile as its file holds it.
    pub fn text(&self) -> String { toml::to_string(self).unwrap_or_default() }

    pub fn wrong(&self, folder: &Path) -> Vec<Problem> {
        let mut all = Vec::new();
        let mut say = |at: String, fix: String| all.push(Problem { at, fix });
        if self.name.trim().is_empty() { say("name".into(), "Write the organisation's name.".into()) }

        let pictures = [("logo.file", self.logo.as_ref().map(|l| &l.file)), ("slates.recess", self.slates.recess.as_ref()),
            ("slates.closed_session", self.slates.closed_session.as_ref()), ("slates.intro", self.slates.intro.as_ref()), ("lower_third", self.lower_third.as_ref())];
        for (at, file) in pictures {
            let Some(file) = file else { continue };
            if !file.components().all(|c| matches!(c, Component::Normal(_))) {
                say(at.into(), format!("{} has to be a file in the profile's own folder.", file.display()));
            } else if !folder.join(file).is_file() {
                say(at.into(), format!("There is no {} in {}. Put it there, or take the line out.", file.display(), folder.display()));
            }
        }
        if let Some(l) = &self.logo { if !(0.0..=1.0).contains(&l.opacity) { say("logo.opacity".into(), "Opacity is from 0 (not seen) to 1 (solid).".into()) } }

        let r = &self.rules;
        for (at, v, least, most) in [("natural_pause_timeout_ms", r.natural_pause_timeout_ms, 300, 10_000),
            ("long_pause_marker_threshold_ms", r.long_pause_marker_threshold_ms, 1000, 600_000), ("wide_shot_fallback_ms", r.wide_shot_fallback_ms, 1000, 600_000)] {
            if !(least..=most).contains(&v) { say(format!("rules.{at}"), format!("Use from {least} to {most} milliseconds; this is {v}.")) }
        }

        if let Some(fix) = crate::hearing::wrong(&self.words) { say("words".into(), fix) }

        let mut cameras = HashSet::new();
        for c in &self.cameras {
            if !cameras.insert(c.id.as_str()) { say(format!("camera {}", c.id), "Two cameras have this id. Give each its own.".into()) }
            if c.source.trim().is_empty() { say(format!("camera {}", c.id), "Say where its picture comes from, such as /dev/video0.".into()) }
            if let Some(a) = &c.control { if a.rsplit_once(':').is_none_or(|(h, p)| h.is_empty() || p.parse::<u16>().is_err()) { say(format!("camera {}", c.id), format!("\"{a}\" is not an address and port, such as 192.168.1.20:52381.")) } }
        }
        let mut mics = HashSet::new();
        for s in &self.seats {
            let at = || format!("seat {}", s.mic_id);
            if !mics.insert(s.mic_id.as_str()) { say(at(), "Two seats have this microphone. Give each seat its own mic_id.".into()) }
            if s.speaker_name.trim().is_empty() { say(at(), "Write who sits here.".into()) }
            if !(-24.0..=24.0).contains(&s.gain_offset_db) { say(at(), "gain_offset_db is from -24 to 24.".into()) }
            match (&s.ptz_camera_id, s.ptz_preset_id) {
                (Some(c), _) if !cameras.contains(c.as_str()) => say(at(), format!("There is no camera \"{c}\". Add it, or use one of: {}.", self.cameras.iter().map(|c| c.id.as_str()).collect::<Vec<_>>().join(", "))),
                (None, Some(_)) => say(at(), "It has a preset but no camera. Add ptz_camera_id.".into()),
                _ => {}
            }
        }
        all
    }

    pub fn seat(&self, mic: &str) -> Option<&Seat> { self.seats.iter().find(|s| s.mic_id == mic) }
}

/// The seats of a list pasted from a spreadsheet or typed: microphone, name and
/// party on a line, with tabs, semicolons or commas between.  Without
/// microphones they are counted from 1.  A seat that was there keeps its camera.
pub fn seats(list: &str, old: &[Seat]) -> Vec<Seat> {
    let mut all: Vec<Seat> = Vec::new();
    for line in list.lines().filter(|l| !l.trim().is_empty()) {
        let by = ['\t', ';', ','].into_iter().find(|c| line.contains(*c)).unwrap_or('\t');
        let mut parts: Vec<&str> = line.split(by).map(str::trim).collect();
        let numbered = parts.len() > 2 || parts.len() == 2 && parts[0].chars().all(|c| c.is_ascii_digit());
        let mic = if numbered { parts.remove(0).to_string() } else { (1..).map(|n: usize| n.to_string()).find(|n| all.iter().all(|s| s.mic_id != *n)).unwrap_or_default() };
        let mut seat = old.iter().find(|s| s.mic_id == mic).cloned().unwrap_or(Seat { mic_id: mic, speaker_name: String::new(), title_or_party: String::new(), ptz_camera_id: None, ptz_preset_id: None, gain_offset_db: 0.0 });
        seat.speaker_name = parts.first().copied().unwrap_or_default().into();
        seat.title_or_party = parts.get(1).copied().unwrap_or_default().into();
        all.push(seat);
    }
    all
}

/// The banner for one speaker.  Names are text, never markup.
pub fn lower_third(svg: &str, name: &str, title: &str) -> String {
    let safe = |s: &str| s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;").replace('\'', "&apos;");
    // Split on the first placeholder so that a name holding the other one is not filled in again.
    svg.split("{{SPEAKER_NAME}}").map(|part| part.replace("{{PARTY_OR_TITLE}}", &safe(title))).collect::<Vec<_>>().join(&safe(name))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(text: &str) -> Result<Profile, Vec<Problem>> {
        let d = tempfile::tempdir().unwrap();
        std::fs::write(d.path().join(FILE), text).unwrap();
        Profile::read(d.path())
    }

    #[test]
    fn a_name_is_enough() {
        let p = read("name = \"Svaledal kommune\"").unwrap();
        assert_eq!(p.rules, Rules::default());
    }

    #[test]
    fn everything_wrong_is_said_at_once() {
        let wrong = read("name = \"X\"\nlower_third = \"../secret.svg\"\n[logo]\nfile = \"logo.png\"\nopacity = 3.0\n[rules]\nwide_shot_fallback_ms = 0\n\
            [[camera]]\nid = \"a\"\nsource = \"test\"\ncontrol = \"nowhere\"\n[[seat]]\nmic_id = \"1\"\nspeaker_name = \"Kari\"\nptz_camera_id = \"b\"\n\
            [[seat]]\nmic_id = \"1\"\nspeaker_name = \"\"\n").unwrap_err();
        let at: Vec<&str> = wrong.iter().map(|p| p.at.as_str()).collect();
        assert_eq!(at, ["logo.file", "lower_third", "logo.opacity", "rules.wide_shot_fallback_ms", "camera a", "seat 1", "seat 1", "seat 1"]);
    }

    #[test]
    fn a_misspelt_setting_is_not_passed_over() {
        let wrong = read("name = \"X\"\n[rules]\nwide_shot_ms = 1\n").unwrap_err();
        assert!(wrong[0].fix.contains("wide_shot_ms"), "{wrong:?}");
    }

    #[test]
    fn what_is_written_reads_the_same() {
        let p = read("name = \"X\"\nsound = \"test\"\n[rules]\nwide_shot_fallback_ms = 9000\n[[camera]]\nid = \"a\"\nsource = \"test\"\nwide_preset = 1\n[[seat]]\nmic_id = \"1\"\nspeaker_name = \"Kari \\\"K\\\" Å\"\nptz_camera_id = \"a\"\ngain_offset_db = 2.5\n").unwrap();
        assert_eq!(read(&p.text()).unwrap(), p);
    }

    #[test]
    fn a_pasted_list_becomes_seats() {
        let old = [Seat { mic_id: "2".into(), speaker_name: "Old".into(), title_or_party: "H".into(), ptz_camera_id: Some("a".into()), ptz_preset_id: Some(4), gain_offset_db: 1.0 }];
        let short = |t: &str| seats(t, &old).into_iter().map(|s| format!("{}|{}|{}|{:?}", s.mic_id, s.speaker_name, s.title_or_party, s.ptz_preset_id)).collect::<Vec<_>>();
        assert_eq!(short("1\tKari Nordmann\tOrdfører\n\n2\tOla, den yngre\tAp"), ["1|Kari Nordmann|Ordfører|None", "2|Ola, den yngre|Ap|Some(4)"]);
        assert_eq!(short("Kari; H\nOla"), ["1|Kari|H|None", "2|Ola||Some(4)"]);
        assert_eq!(short("7, Kari"), ["7|Kari||None"]);
    }

    #[test]
    fn a_name_is_never_markup() {
        let svg = "<text>{{SPEAKER_NAME}}</text><text>{{PARTY_OR_TITLE}}</text>";
        assert_eq!(lower_third(svg, "<b>{{PARTY_OR_TITLE}}", "A & B"), "<text>&lt;b&gt;{{PARTY_OR_TITLE}}</text><text>A &amp; B</text>");
    }
}
