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

/// The fastest a camera gives a mode, and whether that is a rate of its own to ask for.
fn fastest(s: &gst::StructureRef) -> Option<(gst::Fraction, bool)> {
    if let Ok(f) = s.get::<gst::Fraction>("framerate") { return Some((f, true)) }
    if let Ok(l) = s.get::<gst::List>("framerate") { return l.iter().filter_map(|v| v.get::<gst::Fraction>().ok()).max().map(|f| (f, true)) }
    s.get::<gst::FractionRange>("framerate").ok().map(|r| (r.max(), false))
}

/// Of the modes a camera has, the one nearest the picture Svale makes: fast enough first, then
/// the most pixels of its own in that picture, then the least work.  Most cameras give their full
/// size only as JPEG, and plain pictures small or slowly.
fn best_mode(modes: &gst::Caps, jpeg: bool) -> Option<gst::Caps> {
    let (wide, high) = (i64::from(WIDTH), i64::from(HEIGHT));
    modes.iter().filter_map(|s| {
        let plain = s.name() == "video/x-raw";
        if !plain && !(jpeg && s.name() == "image/jpeg") { return None }
        let (w, h) = (s.get::<i32>("width").ok()?, s.get::<i32>("height").ok()?);
        let (rate, exact) = fastest(s)?;
        let (pw, ph) = (i64::from(w), i64::from(h));
        // As it stands in Svale's picture, with borders where the shape differs.
        let fitted = if pw * high >= ph * wide { wide * (ph * wide / pw) } else { high * (pw * high / ph) };
        let mut mode = gst::Caps::builder(s.name()).field("width", w).field("height", h);
        if exact { mode = mode.field("framerate", rate) }
        Some(((rate >= gst::Fraction::new(FPS, 1), fitted.min(pw * ph), -(pw * ph), plain), mode.build()))
    }).max_by_key(|(how, _)| *how).map(|(_, mode)| mode)
}

/// What stands first after one of the computer's own cameras: its best mode, and what opens it.
/// Nothing, when the camera does not say what it has: then it gives what it will.
fn own_mode(src: &gst::Element) -> Vec<gst::Element> {
    let make = gst::ElementFactory::make;
    let jpeg = make("jpegdec").build().ok();
    if src.set_state(gst::State::Ready).is_err() { return Vec::new() }
    let Some(mode) = src.static_pad("src").and_then(|p| best_mode(&p.query_caps(None), jpeg.is_some())) else { return Vec::new() };
    let opened = jpeg.filter(|_| mode.structure(0).is_some_and(|s| s.name() == "image/jpeg"));
    make("capsfilter").property("caps", &mode).build().into_iter().chain(opened).collect()
}

fn run(from: &str, what: What, newest: &Arc<Mutex<Newest>>, stop: &AtomicBool, changed: &dyn Fn(bool, &str)) -> Result<()> {
    let pipe = gst::Pipeline::new();
    let src = element(from, what)?;
    let chain: &[&str] = match what { What::Picture => &["queue", "videoconvert", "videoscale", "videorate"], What::Sound => &["queue", "audioconvert", "audioresample"] };
    let mut all: Vec<gst::Element> = chain.iter().map(|n| gst::ElementFactory::make(n).build()).collect::<Result<_, _>>()?;
    if what == What::Picture { all[2].set_property("add-borders", true) }
    if from.starts_with("/dev/video") { all.splice(0..0, own_mode(&src)); }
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

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_camera_is_asked_for_its_best_mode() {
        gst::init().unwrap();
        // What a laptop's own camera has: its full size fast only as JPEG.
        let modes: gst::Caps = "image/jpeg,width=640,height=480,framerate=30/1; image/jpeg,width=1280,height=720,framerate=30/1; image/jpeg,width=640,height=360,framerate=30/1; \
            video/x-raw,format=YUY2,width=640,height=480,framerate=30/1; video/x-raw,format=YUY2,width=1280,height=720,framerate=10/1; video/x-raw,format=YUY2,width=640,height=360,framerate=30/1".parse().unwrap();
        let chosen = |modes: &gst::Caps, jpeg| best_mode(modes, jpeg).map(|c| c.to_string());
        assert_eq!(chosen(&modes, true).as_deref(), Some("image/jpeg, width=(int)1280, height=(int)720, framerate=(fraction)30/1"));
        // Without what opens JPEG: the largest that is fast enough, not the full size ten times a second.
        assert_eq!(chosen(&modes, false).as_deref(), Some("video/x-raw, width=(int)640, height=(int)480, framerate=(fraction)30/1"));
        // Plain pictures before JPEG when both are as good, the same shape before a larger one, and a choice of rates is left open.
        let both: gst::Caps = "image/jpeg,width=1920,height=1080,framerate=30/1; image/jpeg,width=1280,height=720,framerate=30/1; video/x-raw,width=1280,height=720,framerate=[5/1,60/1]; video/x-raw,width=1280,height=960,framerate=30/1".parse().unwrap();
        assert_eq!(chosen(&both, true).as_deref(), Some("video/x-raw, width=(int)1280, height=(int)720"));
        // A camera that only says "any size" is left to give what it will.
        assert_eq!(chosen(&"video/x-raw,width=[1,4096],height=[1,2160],framerate=[1/1,60/1]".parse().unwrap(), true), None);
    }
}
