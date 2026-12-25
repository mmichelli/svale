//! The transcript, and the captions made from it.
use serde::{Deserialize, Serialize};

/// What was said in one go, with the stream's own time.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Segment { pub start_ms: u64, pub end_ms: u64, #[serde(default)] pub speaker: String, pub text: String }

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cue { pub start_ms: u64, pub end_ms: u64, pub speaker: String, pub lines: Vec<String> }

const LINE: usize = 40;
const LINES: usize = 2;

/// The mark a long silence leaves in the transcript.
pub fn pause_mark(last_end_ms: u64, next_start_ms: u64, threshold_ms: u64) -> Option<String> {
    let gap = next_start_ms.saturating_sub(last_end_ms);
    (gap >= threshold_ms).then(|| format!("[Pause {}s]", gap / 1000))
}

/// A segment as captions of at most two lines, its time shared out by length.
pub fn cues(s: &Segment) -> Vec<Cue> {
    let mut lines: Vec<String> = Vec::new();
    for word in s.text.split_whitespace() {
        match lines.last_mut() {
            Some(l) if l.chars().count() + 1 + word.chars().count() <= LINE => { l.push(' '); l.push_str(word) }
            _ => lines.push(word.into()),
        }
    }
    let len = |l: &[String]| l.iter().map(|x| x.chars().count() as u64).sum::<u64>();
    let (all, span) = (len(&lines).max(1), s.end_ms.saturating_sub(s.start_ms));
    let mut before = 0;
    lines.chunks(LINES).map(|c| {
        let start_ms = s.start_ms + span * before / all;
        before += len(c);
        Cue { start_ms, end_ms: s.start_ms + span * before / all, speaker: s.speaker.clone(), lines: c.to_vec() }
    }).collect()
}

fn clock(ms: u64, dot: char) -> String { format!("{:02}:{:02}:{:02}{dot}{:03}", ms / 3_600_000, ms / 60_000 % 60, ms / 1000 % 60, ms % 1000) }

fn safe(s: &str) -> String { s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;") }

pub fn vtt(segments: &[Segment]) -> String {
    let mut out = String::from("WEBVTT\n");
    for c in segments.iter().flat_map(cues) {
        let who = if c.speaker.is_empty() { String::new() } else { format!("<v {}>", safe(&c.speaker).replace(['\n', '\r'], " ")) };
        out += &format!("\n{} --> {}\n{who}{}\n", clock(c.start_ms, '.'), clock(c.end_ms, '.'), safe(&c.lines.join("\n")));
    }
    out
}

pub fn srt(segments: &[Segment]) -> String {
    segments.iter().flat_map(cues).enumerate()
        .map(|(i, c)| format!("{}\n{} --> {}\n{}\n\n", i + 1, clock(c.start_ms, ','), clock(c.end_ms, ','), c.lines.join("\n"))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seg(text: &str) -> Segment { Segment { start_ms: 3_600_000, end_ms: 3_610_000, speaker: "Kari <Nordmann>".into(), text: text.into() } }

    #[test]
    fn long_speech_is_split_and_keeps_every_word_and_the_whole_time() {
        let text = "Ordføreren viser til saksframlegget og ber om at formannskapet slutter seg til innstillingen slik den foreligger, med den endringen som ble gjort i går.";
        let c = cues(&seg(text));
        assert!(c.len() > 1 && c.iter().all(|c| c.lines.len() <= 2 && c.lines.iter().all(|l| l.chars().count() <= LINE)));
        assert_eq!(c.iter().flat_map(|c| c.lines.clone()).collect::<Vec<_>>().join(" "), text);
        assert_eq!((c[0].start_ms, c.last().unwrap().end_ms), (3_600_000, 3_610_000));
        assert!(c.windows(2).all(|w| w[0].end_ms == w[1].start_ms));
    }

    #[test]
    fn words_cannot_break_the_file() {
        let v = vtt(&[seg("a --> b\n\n<script>")]);
        assert_eq!(v, "WEBVTT\n\n01:00:00.000 --> 01:00:10.000\n<v Kari &lt;Nordmann&gt;>a --&gt; b &lt;script&gt;\n");
        assert!(srt(&[seg("Hei")]).starts_with("1\n01:00:00,000 --> 01:00:10,000\nHei\n"));
    }

    #[test]
    fn silence_says_nothing_and_a_long_pause_is_marked() {
        assert!(cues(&seg("  ")).is_empty());
        assert_eq!(pause_mark(1000, 10_999, 10_000), None);
        assert_eq!(pause_mark(1000, 13_500, 10_000).as_deref(), Some("[Pause 12s]"));
    }
}
