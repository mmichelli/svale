//! Who is speaking, and which camera shows it.
use crate::profile::Profile;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Shot { Seat { mic: String, camera: String, preset: Option<u8> }, Wide { camera: String, preset: Option<u8> } }

/// Follows the microphones.  Of several open ones the last opened counts.
#[derive(Debug, Default)]
pub struct Director { open: Vec<String>, silent_since: Option<u64>, on: Option<Shot> }

impl Director {
    pub fn mic(&mut self, profile: &Profile, mic: &str, open: bool, now_ms: u64) -> Option<Shot> {
        self.open.retain(|m| m != mic);
        if open { self.open.push(mic.into()) }
        self.silent_since = if self.open.is_empty() { self.silent_since.or(Some(now_ms)) } else { None };
        // A microphone without a camera leaves the picture where it is.
        let seat = profile.seat(self.open.last()?)?;
        let camera = seat.ptz_camera_id.clone()?;
        self.cut(Shot::Seat { mic: seat.mic_id.clone(), camera, preset: seat.ptz_preset_id })
    }

    /// Called often: the whole room when every microphone has been closed for a while.
    pub fn tick(&mut self, profile: &Profile, now_ms: u64) -> Option<Shot> {
        if now_ms.saturating_sub(self.silent_since?) < profile.rules.wide_shot_fallback_ms { return None }
        let c = profile.cameras.iter().find(|c| c.wide_preset.is_some()).or(profile.cameras.first())?;
        self.cut(Shot::Wide { camera: c.id.clone(), preset: c.wide_preset })
    }

    pub fn speaking(&self) -> Option<&str> { self.open.last().map(String::as_str) }

    fn cut(&mut self, shot: Shot) -> Option<Shot> {
        if self.on.as_ref() == Some(&shot) { return None }
        self.on = Some(shot.clone());
        Some(shot)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn profile() -> Profile {
        toml::from_str("name = \"X\"\n[[camera]]\nid = \"a\"\nsource = \"test\"\nwide_preset = 0\n[[seat]]\nmic_id = \"1\"\nspeaker_name = \"Kari\"\nptz_camera_id = \"a\"\nptz_preset_id = 1\n\
            [[seat]]\nmic_id = \"2\"\nspeaker_name = \"Ola\"\nptz_camera_id = \"a\"\nptz_preset_id = 2\n").unwrap()
    }
    fn preset(s: Option<Shot>) -> Option<u8> { match s? { Shot::Seat { preset, .. } | Shot::Wide { preset, .. } => preset } }

    #[test]
    fn follows_the_last_opened_and_goes_back() {
        let (p, mut d) = (profile(), Director::default());
        assert_eq!(preset(d.mic(&p, "1", true, 0)), Some(1));
        assert_eq!(preset(d.mic(&p, "2", true, 10)), Some(2));
        assert_eq!(preset(d.mic(&p, "2", false, 20)), Some(1));
        assert_eq!(d.speaking(), Some("1"));
    }

    #[test]
    fn the_whole_room_after_a_silence_and_only_once() {
        let (p, mut d) = (profile(), Director::default());
        d.mic(&p, "1", true, 0);
        assert_eq!(d.tick(&p, 60_000), None);
        d.mic(&p, "1", false, 60_000);
        assert_eq!(d.tick(&p, 67_999), None);
        assert_eq!(preset(d.tick(&p, 68_000)), Some(0));
        assert_eq!(d.tick(&p, 69_000), None);
        assert_eq!(preset(d.mic(&p, "1", true, 70_000)), Some(1));
    }
}
