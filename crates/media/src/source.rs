//! One camera, or the mixer: a pipeline of its own that is started again
//! whenever it fails.  The newest picture, or the last little sound, waits
//! here for the clock to take it.
use anyhow::{bail, Context, Result};
use gst::prelude::*;
use std::{collections::VecDeque, path::Path, sync::{atomic::{AtomicBool, Ordering}, Arc, Mutex}, thread, time::{Duration, Instant}};

pub const WIDTH: i32 = 1280;
pub const HEIGHT: i32 = 720;
pub const FPS: i32 = 25;
/// 20 ms of 48 kHz, one channel, 32-bit float.
pub const CHUNK: usize = 960 * 4;
/// Sound that waits longer than this is late, and the oldest is dropped.
const WAITS: usize = 10 * CHUNK;
const FRESH: Duration = Duration::from_secs(2);

pub fn video_caps() -> gst::Caps {
    gst::Caps::builder("video/x-raw").field("format", "I420").field("width", WIDTH).field("height", HEIGHT)
        .field("framerate", gst::Fraction::new(FPS, 1)).field("pixel-aspect-ratio", gst::Fraction::new(1, 1)).build()
}
pub fn sound_caps() -> gst::Caps {
    gst::Caps::builder("audio/x-raw").field("format", "F32LE").field("rate", 48_000).field("channels", 1).field("layout", "interleaved").build()
}

#[derive(Clone, Copy, PartialEq)]
pub enum What { Picture, Sound }

#[derive(Default)]
struct Newest { picture: Option<(gst::Buffer, Instant)>, sound: VecDeque<u8>, heard: Option<Instant> }

pub struct Source { newest: Arc<Mutex<Newest>>, stop: Arc<AtomicBool>, thread: Option<thread::JoinHandle<()>> }

impl Source {
    /// `changed` is told when it begins to work and when it stops.
    pub fn start(from: String, what: What, changed: impl Fn(bool, &str) + Send + 'static) -> Source {
        let newest = Arc::new(Mutex::new(Newest::default()));
        let stop = Arc::new(AtomicBool::new(false));
        let (n, s) = (newest.clone(), stop.clone());
        let thread = thread::spawn(move || {
            let mut wait = Duration::from_millis(500);
            while !s.load(Ordering::Relaxed) {
                let begun = Instant::now();
                let ended = run(&from, what, &n, &s, &changed);
                if s.load(Ordering::Relaxed) { break }
                // A recording played for a demo has come to its end: again, at once.
                if matches!(ended, Ok(())) && from.starts_with("file://") && begun.elapsed() > Duration::from_secs(1) { continue }
                changed(false, &ended.err().map_or("it stopped".into(), |e| format!("{e:#}")));
                if begun.elapsed() > Duration::from_secs(60) { wait = Duration::from_millis(500) }
                let until = Instant::now() + wait;
                while Instant::now() < until && !s.load(Ordering::Relaxed) { thread::sleep(Duration::from_millis(50)) }
                wait = (wait * 2).min(Duration::from_secs(15));
            }
        });
        Source { newest, stop, thread: Some(thread) }
    }

    /// The newest picture, unless the camera has gone quiet.
    pub fn picture(&self) -> Option<gst::Buffer> {
        let n = self.newest.lock().unwrap();
        n.picture.as_ref().filter(|(_, at)| at.elapsed() < FRESH).map(|(b, _)| b.clone())
    }
    /// The next 20 ms of sound, if that much has come.
    pub fn sound(&self) -> Option<Vec<u8>> {
        let mut n = self.newest.lock().unwrap();
        (n.sound.len() >= CHUNK).then(|| n.sound.drain(..CHUNK).collect())
    }
    /// Forget the sound that waits: it was made before the room went on air.
    pub fn forget(&self) { self.newest.lock().unwrap().sound.clear() }
}
impl Drop for Source {
    fn drop(&mut self) { self.stop.store(true, Ordering::Relaxed); if let Some(t) = self.thread.take() { let _ = t.join(); } }
}

/// The element a source's name stands for.  Built piece by piece, never as a
/// launch line, so that a name in a profile can't add elements of its own.
fn element(from: &str, what: What) -> Result<gst::Element> {
    let make = gst::ElementFactory::make;
    Ok(match (from, what) {
        ("test", What::Picture) => make("videotestsrc").property("is-live", true).property_from_str("pattern", "ball").build()?,
        ("test", What::Sound) => make("audiotestsrc").property("is-live", true).property("volume", 0.1).build()?,
        ("default", What::Sound) => make("autoaudiosrc").build()?,
        ("default", What::Picture) => make("autovideosrc").build()?,
        _ if from.starts_with("/dev/video") => make("v4l2src").property("device", from).build()?,
        _ if ["rtsp://", "rtsps://", "file://", "srt://"].iter().any(|p| from.starts_with(p)) =>
            // Not by the graphics card: its pictures stay in its own memory, where nothing here reaches them.
            make("uridecodebin").property("uri", from).property("force-sw-decoders", true).property("caps", gst::Caps::new_empty_simple(if what == What::Picture { "video/x-raw" } else { "audio/x-raw" })).build()?,
        _ if what == What::Sound && from.starts_with("hw:") => make("alsasrc").property("device", from).build()?,
        _ if what == What::Sound && !from.contains("://") => make("pulsesrc").property("device", from).build()?,
        _ => bail!("\"{from}\" is not a source Svale knows"),
    })
}

fn run(from: &str, what: What, newest: &Arc<Mutex<Newest>>, stop: &AtomicBool, changed: &dyn Fn(bool, &str)) -> Result<()> {
    let pipe = gst::Pipeline::new();
    let src = element(from, what)?;
    let chain: &[&str] = match what { What::Picture => &["queue", "videoconvert", "videoscale", "videorate"], What::Sound => &["queue", "audioconvert", "audioresample"] };
    let mut all: Vec<gst::Element> = chain.iter().map(|n| gst::ElementFactory::make(n).build()).collect::<Result<_, _>>()?;
    if what == What::Picture { all[2].set_property("add-borders", true) }
    let n = newest.clone();
    // A file is played at the speed it was made; a live source as it comes.
    let sink = gst_app::AppSink::builder().caps(&if what == What::Picture { video_caps() } else { sound_caps() })
        .sync(from.starts_with("file://")).max_buffers(4).drop(true)
        .callbacks(gst_app::AppSinkCallbacks::builder().new_sample(move |s| {
            let sample = s.pull_sample().map_err(|_| gst::FlowError::Eos)?;
            let Some(b) = sample.buffer() else { return Ok(gst::FlowSuccess::Ok) };
            let mut n = n.lock().unwrap();
            if what == What::Picture { n.picture = Some((b.to_owned(), Instant::now())) }
            else if let Ok(m) = b.map_readable() {
                n.heard = Some(Instant::now());
                n.sound.extend(m.as_slice());
                let over = n.sound.len().saturating_sub(WAITS);
                if over > 0 { n.sound.drain(..over.next_multiple_of(CHUNK)); }
            }
            Ok(gst::FlowSuccess::Ok)
        }).build()).build();
    all.push(sink.upcast());
    pipe.add(&src)?;
    for e in &all { pipe.add(e)? }
    gst::Element::link_many(&all)?;
    let first = all[0].static_pad("sink").context("no pad")?;
    if src.static_pad("src").is_some() { src.link(&all[0])? }
    else { src.connect_pad_added(move |_, pad| { if !first.is_linked() { let _ = pad.link(&first); } }); }

    struct Off(gst::Pipeline);
    impl Drop for Off { fn drop(&mut self) { let _ = self.0.set_state(gst::State::Null); } }
    let pipe = Off(pipe);
    pipe.0.set_state(gst::State::Playing).context("it can't be opened")?;
    let bus = pipe.0.bus().context("no bus")?;
    let begun = Instant::now();
    let mut told = false;
    while !stop.load(Ordering::Relaxed) {
        if let Some(m) = bus.timed_pop_filtered(gst::ClockTime::from_mseconds(200), &[gst::MessageType::Error, gst::MessageType::Eos]) {
            match m.view() { gst::MessageView::Error(e) => bail!("{}", e.error()), _ => return Ok(()) }
        }
        let last = { let n = newest.lock().unwrap(); if what == What::Picture { n.picture.as_ref().map(|p| p.1) } else { n.heard } }.filter(|at| *at > begun);
        if !told && last.is_some() { told = true; changed(true, "") }
        if last.unwrap_or(begun).elapsed() > Duration::from_secs(if told { 5 } else { 15 }) { bail!("nothing comes from it") }
    }
    Ok(())
}

/// One still picture, as a frame: a file, or the words of a slate.
pub fn still(file: Option<&Path>, svg: &str) -> Result<gst::Buffer> {
    let pipe = gst::Pipeline::new();
    let src: gst::Element = match file {
        Some(f) => gst::ElementFactory::make("filesrc").property("location", f.to_str().context("the name can't be read")?).build()?,
        None => {
            let a = gst_app::AppSrc::builder().caps(&gst::Caps::new_empty_simple("image/svg+xml")).build();
            a.push_buffer(gst::Buffer::from_slice(svg.as_bytes().to_vec()))?;
            a.end_of_stream()?;
            a.upcast()
        }
    };
    let decode = gst::ElementFactory::make("decodebin").build()?;
    let convert = gst::ElementFactory::make("videoconvert").build()?;
    let scale = gst::ElementFactory::make("videoscale").property("add-borders", true).build()?;
    let mut caps = video_caps();
    caps.make_mut().structure_mut(0).unwrap().remove_field("framerate");
    let sink = gst_app::AppSink::builder().caps(&caps).sync(false).build();
    pipe.add_many([&src, &decode, &convert, &scale, sink.upcast_ref()])?;
    src.link(&decode)?;
    gst::Element::link_many([&convert, &scale, sink.upcast_ref()])?;
    let to = convert.static_pad("sink").context("no pad")?;
    decode.connect_pad_added(move |_, p| { if !to.is_linked() { let _ = p.link(&to); } });
    pipe.set_state(gst::State::Playing)?;
    let got = sink.try_pull_sample(gst::ClockTime::from_seconds(10));
    let _ = pipe.set_state(gst::State::Null);
    got.and_then(|s| s.buffer_owned()).with_context(|| format!("{} can't be shown as a picture", file.map_or("The slate".into(), |f| f.display().to_string())))
}
