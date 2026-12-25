//! Speech to text, in a process of its own: the only part of Svale that links
//! a model runtime.  It is given sound on standard input and answers with
//! words (`svale_core::engine`).  It opens no connection and writes no sound.
//!
//!   svale-engine --models DIR [--pause-ms 2000] [--threads N]
//!
//! DIR holds `silero_vad.onnx` and a folder `nb-whisper-*` with an encoder, a
//! decoder and tokens; the largest that is there is used.
//!
//! The recogniser and `repeats.rs` come from Elg's engine.
mod repeats;

use sherpa_onnx::{OfflineRecognizer, OfflineRecognizerConfig, OfflineWhisperModelConfig, SileroVadModelConfig, VadModelConfig, VoiceActivityDetector};
use std::{collections::VecDeque, io::{BufRead, Write}, path::{Path, PathBuf}, sync::{Arc, Condvar, Mutex}, thread, time::Duration};
use svale_core::{engine::{Do, Event}, media::decode};

const RATE: usize = 16_000;
const WINDOW: usize = 512;
/// Longer than this without a pause, and a turn is cut.
const LONGEST: f32 = 20.0;
/// A turn's sound is kept from a little before it was noticed.
const BEFORE: usize = RATE / 2;
/// Words so far are read this often.
const OFTEN: usize = RATE * 3 / 2;

struct Piece { id: u64, start_ms: u64, end_ms: u64, sound: Vec<f32> }
#[derive(Default)]
struct Todo { pieces: VecDeque<Piece>, live: Option<Piece>, last: bool }
type Shared = Arc<(Mutex<Todo>, Condvar)>;

fn say(e: &Event) {
    let mut out = std::io::stdout().lock();
    let line = serde_json::to_string(e).unwrap_or_default();
    // The station is gone when nobody reads: end too.
    if writeln!(out, "{line}").and_then(|_| out.flush()).is_err() { std::process::exit(0) }
}

fn model(dir: &Path) -> Option<(PathBuf, String)> {
    let mut all: Vec<(u64, PathBuf, String)> = std::fs::read_dir(dir).ok()?.flatten().filter_map(|e| {
        let name = e.file_name().into_string().ok()?;
        if !name.starts_with("nb-whisper-") { return None }
        let size = std::fs::metadata(part(&e.path(), "encoder")?).ok()?.len();
        part(&e.path(), "decoder")?; part(&e.path(), "tokens")?;
        Some((size, e.path(), name))
    }).collect();
    all.sort();
    all.pop().map(|(_, p, n)| (p, n))
}
fn part(dir: &Path, what: &str) -> Option<PathBuf> {
    std::fs::read_dir(dir).ok()?.flatten().map(|e| e.path()).find(|p| p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.contains(what)))
}

fn recogniser(dir: &Path, threads: i32) -> Result<OfflineRecognizer, String> {
    let file = |w: &str| part(dir, w).map(|p| p.display().to_string());
    let mut c = OfflineRecognizerConfig::default();
    c.model_config.whisper = OfflineWhisperModelConfig { encoder: file("encoder"), decoder: file("decoder"), language: Some("no".into()), task: Some("transcribe".into()), tail_paddings: -1, ..Default::default() };
    c.model_config.tokens = file("tokens");
    c.model_config.num_threads = threads;
    c.model_config.provider = Some("cpu".into());
    c.decoding_method = Some("greedy_search".into());
    OfflineRecognizer::create(&c).ok_or_else(|| format!("The speech model in {} can't be loaded.", dir.display()))
}

fn read(model: &OfflineRecognizer, sound: &[f32]) -> String {
    let s = model.create_stream();
    // Six tokens a second, the library's own limit, cuts Norwegian speech short (measured for Elg).
    s.set_option("max_tokens_per_second", "12");
    s.accept_waveform(RATE as i32, sound);
    model.decode(&s);
    let text = s.get_result().map(|r| r.text.trim().to_string()).unwrap_or_default();
    if text.chars().any(char::is_alphanumeric) { repeats::said_once(&text) } else { String::new() }
}

/// Finds the turns in the sound and queues them.
struct Ear { vad: VoiceActivityDetector, all: Shared, id: u64,
    /// The sound since `starts`, counted in samples since the last break, whose time was `base_ms`.
    tape: Vec<f32>, starts: usize, base_ms: Option<u64>, turn: Option<usize>, read_to: usize, fed: usize }

impl Ear {
    fn end(&self) -> usize { self.starts + self.tape.len() }
    fn ms(&self, at: usize) -> u64 { self.base_ms.unwrap_or(0) + (at * 1000 / RATE) as u64 }

    fn sound(&mut self, at_ms: u64, pcm: &[u8]) {
        // Sound that does not follow on what came before begins anew.
        if self.base_ms.is_some() && self.ms(self.end()).abs_diff(at_ms) > 500 { self.finish() }
        self.base_ms.get_or_insert(at_ms);
        self.tape.extend(pcm.as_chunks::<2>().0.iter().map(|b| f32::from(i16::from_le_bytes(*b)) / 32768.0));
        while self.end() - self.fed >= WINDOW {
            let at = self.fed - self.starts;
            self.vad.accept_waveform(&self.tape[at..at + WINDOW]);
            self.fed += WINDOW;
            self.taken();
        }
        if self.vad.detected() {
            let from = *self.turn.get_or_insert(self.fed.saturating_sub(BEFORE).max(self.starts));
            if self.end() - self.read_to.max(from) >= OFTEN {
                self.read_to = self.end();
                let (start_ms, end_ms, sound) = (self.ms(from), self.ms(self.end()), self.tape[from - self.starts..].to_vec());
                let (lock, bell) = &*self.all;
                let mut t = lock.lock().unwrap();
                // Only the newest is worth reading, and only when nothing finished waits.
                t.live = t.pieces.is_empty().then_some(Piece { id: 0, start_ms, end_ms, sound });
                bell.notify_one();
            }
        } else {
            self.turn = None;
            let keep = self.end().saturating_sub(RATE * 2);
            if keep > self.starts { self.tape.drain(..keep - self.starts); self.starts = keep; }
        }
    }

    fn taken(&mut self) {
        while !self.vad.is_empty() {
            let Some(seg) = self.vad.front() else { break };
            let (start, sound) = (seg.start().max(0) as usize, seg.samples().to_vec());
            drop(seg);
            self.vad.pop();
            self.id += 1;
            let p = Piece { id: self.id, start_ms: self.ms(start), end_ms: self.ms(start + sound.len()), sound };
            say(&Event::Heard { id: p.id, start_ms: p.start_ms, end_ms: p.end_ms });
            let (lock, bell) = &*self.all;
            let mut t = lock.lock().unwrap();
            t.live = None;
            t.pieces.push_back(p);
            bell.notify_one();
            self.turn = None;
        }
    }

    /// The end of what hangs together: a break, or the end.
    fn finish(&mut self) {
        self.vad.flush();
        self.taken();
        self.vad.reset();
        self.tape.clear();
        (self.starts, self.fed, self.read_to, self.base_ms, self.turn) = (0, 0, 0, None, None);
    }
}

fn work() -> Result<(), String> {
    let args: Vec<String> = std::env::args().collect();
    let arg = |n: &str| args.iter().position(|a| a == n).and_then(|i| args.get(i + 1)).cloned();
    let dir = PathBuf::from(arg("--models").ok_or("Say where the models are: --models DIR")?);
    let pause: f32 = arg("--pause-ms").and_then(|p| p.parse().ok()).unwrap_or(2000.0);
    let threads = arg("--threads").and_then(|t| t.parse().ok()).unwrap_or_else(|| thread::available_parallelism().map_or(2, |n| (n.get() / 2).clamp(1, 6)) as i32);
    let (folder, name) = model(&dir).ok_or_else(|| format!("There is no speech model in {}. Fetch one with scripts/get-models.sh.", dir.display()))?;
    let silero = dir.join("silero_vad.onnx");
    if !silero.is_file() { return Err(format!("There is no {}. Fetch it with scripts/get-models.sh.", silero.display())) }
    let vad = VoiceActivityDetector::create(&VadModelConfig { silero_vad: SileroVadModelConfig { model: Some(silero.display().to_string()), threshold: 0.5,
        min_silence_duration: pause / 1000.0, min_speech_duration: 0.25, max_speech_duration: LONGEST, window_size: WINDOW as i32 },
        sample_rate: RATE as i32, num_threads: 1, ..Default::default() }, 60.0).ok_or("The voice detection model can't be loaded.")?;
    let reader = recogniser(&folder, threads)?;
    say(&Event::Ready { model: name });

    let all: Shared = Arc::default();
    let mine = all.clone();
    let writer = thread::spawn(move || loop {
        let (lock, bell) = &*mine;
        let mut t = lock.lock().unwrap();
        while t.pieces.is_empty() && t.live.is_none() && !t.last { t = bell.wait(t).unwrap() }
        let (piece, live) = match t.pieces.pop_front() { Some(p) => (p, false), None => match t.live.take() { Some(p) => (p, true), None => return } };
        let behind: usize = t.pieces.iter().map(|p| p.sound.len()).sum();
        drop(t);
        let text = read(&reader, &piece.sound);
        let Piece { id, start_ms, end_ms, .. } = piece;
        match (live, text.is_empty()) {
            // The turn may have ended while this was read: then its words so far are old.
            (true, false) => if lock.lock().unwrap().pieces.is_empty() { say(&Event::Saying { start_ms, end_ms, text }) },
            (true, true) => {}
            (false, true) => say(&Event::Nothing { id }),
            (false, false) => say(&Event::Segment { id, start_ms, end_ms, text }),
        }
        if behind > RATE * 10 { say(&Event::Behind { ms: (behind * 1000 / RATE) as u64 }) }
    });

    let mut ear = Ear { vad, all: all.clone(), id: 0, tape: Vec::new(), starts: 0, base_ms: None, turn: None, read_to: 0, fed: 0 };
    for line in std::io::stdin().lock().lines().map_while(Result::ok) {
        match serde_json::from_str(&line) {
            Ok(Do::Sound { at_ms, pcm }) => if let Some(b) = decode(&pcm) { ear.sound(at_ms, &b) },
            Ok(Do::Break) => ear.finish(),
            Ok(Do::Stop) => break,
            Err(e) => say(&Event::Trouble { what: format!("A command could not be read: {e}") }),
        }
    }
    ear.finish();
    all.0.lock().unwrap().last = true;
    all.1.notify_one();
    while !writer.is_finished() { thread::sleep(Duration::from_millis(20)) }
    say(&Event::Done);
    Ok(())
}

fn main() {
    if let Err(what) = work() { say(&Event::Trouble { what }); std::process::exit(1) }
}
