//! Picture and sound, in a process of its own (see `svale_core::media`).
//!
//!   cameras ─┐                       ┌─▶ encoder ─▶ gate ─▶ recording
//!   slates ──┴─▶ clock ─▶ logo, banner ─▶ preview    └────▶ server (SRT)
//!   mixer ─────▶ clock ─▶ gain ─┬─▶ broadcast sound ─▶ gate
//!                               └─▶ speech sound ─▶ gate ─▶ standard output
//!
//! The clock hands on the room's picture and sound only while the meeting is
//! on air.  Otherwise a slate and silence go in, so nothing said in a closed
//! session is ever inside the pipeline.
mod out;
mod source;

use anyhow::{bail, Context, Result};
use gst::prelude::*;
use out::Out;
use source::{Source, What, CHUNK, FPS};
use std::{collections::HashMap, io::{BufRead, Write}, sync::{atomic::{AtomicBool, Ordering}, mpsc, Arc, Mutex}, thread, time::{Duration, Instant}};
use svale_core::{media::{encode, Do, Event, Server, Setup}, meeting::Mode};

fn slate(words: &str, colour: Option<&str>) -> String {
    let back = colour.unwrap_or("#1F4DA1");
    format!(r##"<svg xmlns="http://www.w3.org/2000/svg" width="1280" height="720"><rect width="1280" height="720" fill="{back}"/><text x="640" y="380" font-family="sans-serif" font-size="64" fill="#ffffff" text-anchor="middle">{words}</text></svg>"##)
}
const EMPTY: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="1280" height="720"/>"#;

struct Gate { mode: Mode, look: bool, file: Option<(Out, std::path::PathBuf, bool)>, stream: Option<Out>, on: String }
type Shared = Arc<Mutex<Gate>>;
type Say = mpsc::SyncSender<Event>;

struct Main { pipe: gst::Pipeline, video: gst_app::AppSrc, sound: gst_app::AppSrc, encoder: String }

impl Main {
    fn build(setup: &Setup, gate: &Shared, say: &Say) -> Result<Main> {
        let (name, encoder) = encoder(setup.kbit)?;
        let logo = if setup.logo.is_some() { "gdkpixbufoverlay name=logo !" } else { "" };
        let pipe = gst::parse::launch(&format!(
            "appsrc name=video ! videoconvert ! {logo} videoconvert ! rsvgoverlay name=banner ! tee name=v \
             v. ! queue ! videoconvert name=in  h264parse name=parse config-interval=-1 ! video/x-h264,stream-format=byte-stream,alignment=au ! appsink name=h264 sync=false \
             v. ! queue leaky=downstream max-size-buffers=2 ! videorate drop-only=true ! video/x-raw,framerate=10/1 ! videoscale ! video/x-raw,width=960,height=540 ! videoconvert ! jpegenc quality=70 ! appsink name=preview sync=false max-buffers=2 drop=true \
             appsrc name=sound ! level name=input post-messages=true interval=100000000 ! volume name=gain ! tee name=a \
             a. ! queue ! audiocheblimit mode=high-pass cutoff=80 poles=4 ! audiodynamic characteristics=soft-knee mode=compressor threshold=0.18 ratio=0.35 ! volume volume=1.8 ! audiodynamic characteristics=hard-knee mode=compressor threshold=0.8 ratio=0.0 ! audioconvert ! avenc_aac bitrate=128000 ! aacparse ! audio/mpeg,stream-format=adts ! appsink name=aac sync=false \
             a. ! queue ! audiochebband mode=band-pass lower-frequency=80 upper-frequency=7500 poles=4 ! audioconvert ! audioresample ! audio/x-raw,format=S16LE,rate=48000,channels=1 ! webrtcdsp echo-cancel=false noise-suppression=true gain-control=true ! audioconvert ! audioresample ! audio/x-raw,format=S16LE,rate=16000,channels=1 ! level name=speech post-messages=true interval=100000000 ! appsink name=pcm sync=false"))?
            .downcast::<gst::Pipeline>().map_err(|_| anyhow::anyhow!("not a pipeline"))?;
        let get = |n: &str| pipe.by_name(n).with_context(|| format!("no {n}"));
        pipe.add(&encoder)?;
        gst::Element::link_many([&get("in")?, &encoder, &get("parse")?])?;
        get("banner")?.set_property("data", EMPTY);
        if let Some(l) = &setup.logo {
            let e = get("logo")?;
            e.set_property("location", l.file.to_str().context("the logo's name can't be read")?);
            e.set_property("offset-x", l.x); e.set_property("offset-y", l.y); e.set_property("alpha", l.opacity);
        }
        let app = |n: &str, caps: gst::Caps| -> Result<gst_app::AppSrc> {
            let s = get(n)?.downcast::<gst_app::AppSrc>().map_err(|_| anyhow::anyhow!("not a source"))?;
            s.set_caps(Some(&caps)); s.set_format(gst::Format::Time); s.set_is_live(true); s.set_max_bytes(32 << 20);
            s.set_property_from_str("leaky-type", "downstream");
            Ok(s)
        };
        let (video, sound) = (app("video", source::video_caps())?, app("sound", source::sound_caps())?);
        let base = gst::ClockTime::from_mseconds(setup.base_ms);
        let sink = |n: &str, f: Box<dyn Fn(&gst::Buffer) + Send>| -> Result<()> {
            let s = get(n)?.downcast::<gst_app::AppSink>().map_err(|_| anyhow::anyhow!("not a sink"))?;
            s.set_callbacks(gst_app::AppSinkCallbacks::builder().new_sample(move |s| {
                let sample = s.pull_sample().map_err(|_| gst::FlowError::Eos)?;
                let Some(mut b) = sample.buffer_owned() else { return Ok(gst::FlowSuccess::Ok) };
                // An encoder may count from another beginning (x264 and NVENC add 1000 hours): back to the stream's own time.
                if let Some(seg) = sample.segment().and_then(|s| s.downcast_ref::<gst::ClockTime>()) {
                    let (pts, dts) = (b.pts().and_then(|t| seg.to_running_time(t)), b.dts().and_then(|t| seg.to_running_time(t)));
                    let b = b.make_mut(); b.set_pts(pts.map(|t| t + base)); b.set_dts(dts.map(|t| t + base));
                }
                f(&b);
                Ok(gst::FlowSuccess::Ok)
            }).build());
            Ok(())
        };
        for (n, is_video) in [("h264", true), ("aac", false)] {
            let (g, tell) = (gate.clone(), say.clone());
            sink(n, Box::new(move |b| {
                let mut g = g.lock().unwrap();
                if g.mode == Mode::Shut { return }
                if let Some((f, path, told)) = &mut g.file {
                    f.push(is_video, b);
                    if let (false, Some(at)) = (*told, f.begun()) { *told = true; let _ = tell.try_send(Event::FileBegun { path: path.clone(), at_ms: at.mseconds() }); }
                }
                if let Some(s) = &mut g.stream { s.push(is_video, b) }
            }))?;
        }
        let (g, tell) = (gate.clone(), say.clone());
        sink("pcm", Box::new(move |b| {
            if g.lock().unwrap().mode != Mode::Live { return }
            if let (Some(at), Ok(m)) = (b.pts(), b.map_readable()) { let _ = tell.send(Event::Sound { at_ms: at.mseconds(), pcm: encode(m.as_slice()) }); }
        }))?;
        let (g, tell) = (gate.clone(), say.clone());
        sink("preview", Box::new(move |b| {
            // Before the meeting the picture comes from `looking` instead.
            if g.lock().unwrap().look { return }
            if let Ok(m) = b.map_readable() { let _ = tell.try_send(Event::Preview { jpeg: encode(m.as_slice()) }); }
        }))?;
        pipe.set_state(gst::State::Playing)?;
        Ok(Main { pipe, video, sound, encoder: name })
    }
}

/// The first encoder that this computer can really open.
fn encoder(kbit: u32) -> Result<(String, gst::Element)> {
    let key = (FPS * 2) as u32;
    let wanted = std::env::var("SVALE_ENCODER").ok();
    for name in ENCODERS {
        if wanted.as_deref().is_some_and(|w| w != name) { continue }
        let Ok(e) = gst::ElementFactory::make(name).build() else { continue };
        for (k, v) in [("bitrate", kbit.to_string()), ("gop-size", key.to_string()), ("key-int-max", key.to_string()), ("max-keyframe-interval", key.to_string()),
            ("bframes", "0".into()), ("b-frames", "0".into()), ("zerolatency", "true".into()), ("tune", "zerolatency".into()), ("speed-preset", "veryfast".into()), ("realtime", "true".into()), ("allow-frame-reordering", "false".into())] {
            if e.find_property(k).is_some() && !(k == "tune" && name != "x264enc") { e.set_property_from_str(k, &v) }
        }
        if works(&e) { return Ok((name.into(), e)) }
    }
    bail!("No video encoder works on this computer. Install GStreamer's x264 plugin.")
}

/// Whether an encoder really encodes.  A graphics card that is busy lets
/// itself be opened and refuses the first picture.
fn works(encoder: &gst::Element) -> bool {
    let pipe = gst::Pipeline::new();
    let make = gst::ElementFactory::make;
    let (Ok(from), Ok(convert), Ok(to)) = (make("appsrc").property("caps", "video/x-raw,format=I420,width=1280,height=720,framerate=25/1".parse::<gst::Caps>().ok()).property("format", gst::Format::Time).build(),
        make("videoconvert").build(), make("fakesink").property("sync", false).build()) else { return false };
    let all = [&from, &convert, encoder, &to];
    let good = pipe.add_many(all).is_ok() && gst::Element::link_many(all).is_ok() && pipe.set_state(gst::State::Playing).is_ok() && {
        if let Some(from) = from.downcast_ref::<gst_app::AppSrc>() {
            for i in 0..3 {
                let mut b = gst::Buffer::from_slice(vec![128u8; 1280 * 720 * 3 / 2]);
                if let Some(b) = b.get_mut() { b.set_pts(gst::ClockTime::from_mseconds(40 * i)); b.set_duration(gst::ClockTime::from_mseconds(40)); }
                let _ = from.push_buffer(b);
            }
            let _ = from.end_of_stream();
        }
        pipe.bus().and_then(|b| b.timed_pop_filtered(gst::ClockTime::from_seconds(5), &[gst::MessageType::Eos, gst::MessageType::Error])).is_some_and(|m| m.type_() == gst::MessageType::Eos)
    };
    let _ = pipe.set_state(gst::State::Null);
    let _ = pipe.remove(encoder);
    good
}

/// What the clerk sees before the meeting: a small pipeline of its own, which
/// leads to this computer's window and nowhere else.
fn looking(say: &Say) -> Result<(gst::Pipeline, gst_app::AppSrc)> {
    let pipe = gst::parse::launch("appsrc name=from ! queue leaky=downstream max-size-buffers=2 ! videoscale ! video/x-raw,width=960,height=540 ! videoconvert ! jpegenc quality=70 ! appsink name=to sync=false max-buffers=2 drop=true")?
        .downcast::<gst::Pipeline>().map_err(|_| anyhow::anyhow!("not a pipeline"))?;
    let (Some(from), Some(to)) = (pipe.by_name("from").and_downcast::<gst_app::AppSrc>(), pipe.by_name("to").and_downcast::<gst_app::AppSink>()) else { bail!("no way through") };
    from.set_caps(Some(&source::video_caps())); from.set_format(gst::Format::Time); from.set_is_live(true);
    let tell = say.clone();
    to.set_callbacks(gst_app::AppSinkCallbacks::builder().new_sample(move |s| {
        let sample = s.pull_sample().map_err(|_| gst::FlowError::Eos)?;
        if let Some(Ok(m)) = sample.buffer().map(|b| b.map_readable()) { let _ = tell.try_send(Event::Preview { jpeg: encode(m.as_slice()) }); }
        Ok(gst::FlowSuccess::Ok)
    }).build());
    pipe.set_state(gst::State::Playing)?;
    Ok((pipe, from))
}
/// The cameras and microphones of this computer, as `[{"what", "name", "source"}]`.
fn devices() -> Result<String> {
    let monitor = gst::DeviceMonitor::new();
    monitor.add_filter(Some("Video/Source"), None);
    monitor.add_filter(Some("Audio/Source"), None);
    monitor.start()?;
    let mut all: Vec<[String; 3]> = Vec::new();
    for d in monitor.devices() {
        let p = d.properties();
        let read = |k: &str| p.as_ref().and_then(|p| p.get::<String>(k).ok());
        let picture = d.device_class().starts_with("Video");
        let source = if picture { read("api.v4l2.path").or_else(|| read("device.path")) }
            else if read("device.class").as_deref() == Some("monitor") { None }
            else { read("node.name").or_else(|| d.find_property("internal-name").map(|_| d.property::<String>("internal-name"))) };
        // Two parts of the system may each tell of the same one.
        if let Some(s) = source.filter(|s| !s.ends_with(".monitor") && all.iter().all(|a| a[2] != *s)) { all.push([if picture { "camera" } else { "sound" }.into(), d.display_name().into(), s]) }
    }
    monitor.stop();
    // The card itself is only for a computer without a sound system on top of it.
    if all.iter().any(|a| a[0] == "sound" && !a[2].starts_with("hw:")) { all.retain(|a| !a[2].starts_with("hw:")) }
    Ok(serde_json::to_string(&all.iter().map(|[what, name, source]| serde_json::json!({"what": what, "name": name, "source": source})).collect::<Vec<_>>())?)
}
/// How loud a piece of sound is, in dBFS.
fn loud(pcm: &[u8]) -> f64 {
    let (n, sum) = pcm.as_chunks::<4>().0.iter().fold((0u32, 0f64), |(n, s), b| { let v = f64::from(f32::from_le_bytes(*b)); (n + 1, s + v * v) });
    if n == 0 || sum <= 0.0 { -90.0 } else { (10.0 * (sum / f64::from(n)).log10()).max(-90.0) }
}

/// Hands the main pipeline one picture every 40 ms and one piece of sound
/// every 20 ms, whatever the cameras and the mixer do.
fn clock(main: &Main, (look, say): (gst_app::AppSrc, Say), gate: Shared, cameras: Arc<HashMap<String, Source>>, mixer: Arc<Source>, slates: [gst::Buffer; 3], stop: Arc<AtomicBool>) -> thread::JoinHandle<()> {
    let (video, sound, pipe) = (main.video.clone(), main.sound.clone(), main.pipe.clone());
    thread::spawn(move || {
        while pipe.current_running_time().is_none() { if stop.load(Ordering::Relaxed) { return } thread::sleep(Duration::from_millis(5)) }
        let start = pipe.current_running_time().unwrap_or_default();
        let (begun, mut i) = (Instant::now(), 0u64);
        let [recess, closed, nothing] = slates;
        let mut peak = -90.0f64;
        while !stop.load(Ordering::Relaxed) {
            let due = Duration::from_millis(20 * i);
            if let Some(wait) = due.checked_sub(begun.elapsed()) { thread::sleep(wait) }
            // The computer slept or stood still: go on from now, not through all that was missed.
            if begun.elapsed() > due + Duration::from_secs(1) { i = begun.elapsed().as_millis() as u64 / 20 }
            let pts = start + gst::ClockTime::from_mseconds(20 * i);
            // The mode is held while the picture and the sound are taken.
            let g = gate.lock().unwrap();
            let live = g.mode == Mode::Live;
            let heard = live.then(|| mixer.sound()).flatten().unwrap_or_else(|| vec![0; CHUNK]);
            let picture = i.is_multiple_of(2).then(|| match g.mode {
                Mode::Live => cameras.get(&g.on).and_then(Source::picture).unwrap_or_else(|| nothing.clone()),
                Mode::Slate => recess.clone(),
                Mode::Shut => closed.clone(),
            });
            let seen = (g.look && g.mode == Mode::Shut).then(|| (mixer.sound(), i.is_multiple_of(5).then(|| cameras.get(&g.on).and_then(Source::picture).unwrap_or_else(|| nothing.clone()))));
            drop(g);
            let stamp = |mut b: gst::Buffer, ms: u64| { let m = b.make_mut(); m.set_pts(pts); m.set_dts(gst::ClockTime::NONE); m.set_duration(gst::ClockTime::from_mseconds(ms)); b };
            let _ = sound.push_buffer(stamp(gst::Buffer::from_mut_slice(heard), 20));
            if let Some(p) = picture { let _ = video.push_buffer(stamp(p, 40)); }
            if let Some((heard, picture)) = seen {
                peak = peak.max(heard.map_or(-90.0, |h| loud(&h)));
                if let Some(p) = picture { let _ = look.push_buffer(stamp(p, 100)); let _ = say.try_send(Event::Level { input: peak, speech: -90.0 }); peak = -90.0; }
            }
            i += 1;
        }
    })
}

/// Keeps the stream to the server up while there is something to send.
fn keep_stream(to: Arc<Mutex<Option<Server>>>, base_ms: u64, pipe: gst::Pipeline, gate: Shared, say: Say, stop: Arc<AtomicBool>) -> thread::JoinHandle<()> {
    thread::spawn(move || {
        let (mut up, mut tried) = (false, None::<Instant>);
        let mut using = None::<Server>;
        // How many packets the server has said it has, and when that last grew.
        let (mut acked, mut grew) = (0, Instant::now());
        while !stop.load(Ordering::Relaxed) {
            thread::sleep(Duration::from_millis(200));
            let asked = to.lock().unwrap().clone();
            let moved = asked != using;
            if moved { using = asked; tried = None }
            let mut g = gate.lock().unwrap();
            let now = g.stream.as_ref().map_or(0, Out::acked);
            if now > acked { grew = Instant::now() }
            acked = now;
            if moved || g.stream.as_ref().is_some_and(|s| s.failed().is_some()) || g.stream.is_some() && grew.elapsed() > out::SILENT {
                let gone = g.stream.take();
                drop(g);
                if let Some(s) = gone { s.cut() }
                acked = 0;
                g = gate.lock().unwrap();
            }
            let there = g.stream.is_some();
            let wanted = g.mode != Mode::Shut;
            drop(g);
            if let (Some(server), true) = (&using, wanted && !there && tried.is_none_or(|t| t.elapsed() > out::RETRY)) {
                tried = Some(Instant::now());
                let from = pipe.current_running_time().unwrap_or_default();
                if let Ok(s) = Out::stream(server, from + gst::ClockTime::from_mseconds(base_ms)) {
                    let mut g = gate.lock().unwrap();
                    if g.mode == Mode::Shut { drop(g); s.cut() } else { g.stream = Some(s); drop(g); grew = Instant::now(); acked = 0; key(&pipe, pipe.current_running_time().unwrap_or(from)) }
                }
            }
            let now = acked > 0;
            if now != up { up = now; let _ = say.send(Event::Server { up }); }
        }
    })
}

/// The first picture from `at` on is to be one that playing can begin with.
fn key(pipe: &gst::Pipeline, at: gst::ClockTime) {
    if let Some(p) = pipe.by_name("parse").and_then(|e| e.static_pad("sink")) {
        let _ = p.push_event(gst::event::CustomUpstream::builder(gst::Structure::builder("GstForceKeyUnit").field("running-time", at).field("all-headers", true).field("count", 0u32).build()).build());
    }
}

/// Carry out a change of mode.  Returns when it has happened.
fn change(mode: Mode, gate: &Shared, main: &Main, setup: &Setup, mixer: &Source, say: &Say) -> Result<()> {
    let now = main.pipe.current_running_time().unwrap_or_default();
    let mut g = gate.lock().unwrap();
    if mode == Mode::Live && g.mode != Mode::Live { mixer.forget() }
    g.mode = mode;
    g.look = false;
    if mode == Mode::Shut {
        let (file, stream) = (g.file.take(), g.stream.take());
        drop(g);
        if let Some(s) = stream { s.cut() }
        if let Some((f, path, _)) = file { let whole = f.end();
            if let Ok(f) = std::fs::OpenOptions::new().append(true).open(&path) { let _ = f.sync_all(); }
            say.send(Event::FileClosed { path, whole })?; }
    } else if g.file.is_none() {
        let path = out::free(&setup.recordings, &setup.meeting);
        let made = Out::file(&path, now + gst::ClockTime::from_mseconds(setup.base_ms));
        match made { Ok(f) => g.file = Some((f, path, false)), Err(e) => { drop(g); say.send(Event::Trouble { what: format!("The meeting is not being recorded: {e:#}") })?; } }
        key(&main.pipe, now);
    }
    Ok(())
}

/// The video encoders Svale can use, the graphics card's first.
const ENCODERS: [&str; 5] = ["nvh264enc", "vah264enc", "vtenc_h264", "mfh264enc", "x264enc"];

/// What this computer's GStreamer lacks, by the package each part comes in.
fn missing() -> Vec<String> {
    let needs: [(&str, &[&str]); 5] = [
        ("base plugins", &["appsrc", "videoconvert", "videoscale", "videorate", "audioconvert", "audioresample", "volume", "decodebin"]),
        ("good plugins", &["level", "mp4mux", "jpegenc", "audiocheblimit", "audiodynamic", "gdkpixbufoverlay", "aacparse", "jpegdec"]),
        ("bad plugins", &["srtsink", "rsvgoverlay", "rsvgdec", "webrtcdsp", "mpegtsmux", "h264parse"]),
        ("libav plugin", &["avenc_aac"]), ("core", &["queue", "tee", "filesink"])];
    let encoder = ENCODERS.iter().any(|e| gst::ElementFactory::find(e).is_some());
    needs.iter().filter_map(|(package, parts)| {
        let gone: Vec<&str> = parts.iter().copied().filter(|p| gst::ElementFactory::find(p).is_none()).collect();
        (!gone.is_empty()).then(|| format!("{} (in GStreamer's {package})", gone.join(", ")))
    }).chain((!encoder).then(|| "a video encoder, such as x264enc (in GStreamer's ugly plugins)".to_string())).collect()
}

fn work(say: Say) -> Result<()> {
    let mut lines = std::io::stdin().lock().lines();
    let Some(first) = lines.next() else { return Ok(()) };
    let Do::Open(setup) = serde_json::from_str(&first?)? else { bail!("The first line has to be \"open\"") };
    gst::init()?;
    let missing = missing();
    if !missing.is_empty() { bail!("GStreamer is missing parts Svale needs: {}", missing.join("; ")) }
    std::fs::create_dir_all(&setup.recordings).with_context(|| format!("{} can't be made", setup.recordings.display()))?;

    let still = |file: Option<&std::path::PathBuf>, words: &str| source::still(file.map(|f| f.as_path()), &slate(words, setup.colour.as_deref())).or_else(|e| {
        say.send(Event::Trouble { what: format!("{e:#}") })?; source::still(None, &slate(words, setup.colour.as_deref())) });
    let slates = [still(setup.recess.as_ref(), "Møtet har pause")?, still(setup.closed.as_ref(), "Møtet er lukket")?, still(None, "Venter på bilde")?];

    let gate: Shared = Arc::new(Mutex::new(Gate { mode: Mode::Shut, look: false, file: None, stream: None, on: setup.cameras.first().map_or(String::new(), |c| c.id.clone()) }));
    let main = Main::build(&setup, &gate, &say)?;
    let cameras: Arc<HashMap<String, Source>> = Arc::new(setup.cameras.iter().map(|c| {
        let (tell, id) = (say.clone(), c.id.clone());
        (c.id.clone(), Source::start(c.source.clone(), What::Picture, move |up, why| {
            let _ = tell.send(Event::Camera { id: id.clone(), up });
            if !up { let _ = tell.send(Event::Trouble { what: format!("Camera {id}: {why}") }); }
        }))
    }).collect());
    let tell = say.clone();
    let mixer = Arc::new(Source::start(setup.sound.clone(), What::Sound, move |up, why| {
        let _ = tell.send(Event::Microphone { up });
        if !up { let _ = tell.send(Event::Trouble { what: format!("The sound: {why}") }); }
    }));
    let (look_pipe, look) = looking(&say)?;
    let stop = Arc::new(AtomicBool::new(false));
    let mut threads = vec![clock(&main, (look, say.clone()), gate.clone(), cameras.clone(), mixer.clone(), slates, stop.clone())];
    let server = Arc::new(Mutex::new(setup.server.clone()));
    threads.push(keep_stream(server.clone(), setup.base_ms, main.pipe.clone(), gate.clone(), say.clone(), stop.clone()));
    threads.push(watch(&main, &gate, &say, &stop));
    threads.push(to_disk(gate.clone(), stop.clone()));
    say.send(Event::Ready { encoder: main.encoder.clone() })?;

    for line in lines {
        match serde_json::from_str::<Do>(&line?) {
            Ok(Do::Mode { n, mode }) => { change(mode, &gate, &main, &setup, &mixer, &say)?; say.send(Event::Done { n })?; }
            // Never once a session is closed: only a change of mode can follow it, and that ends it.
            Ok(Do::Look { on }) => { let mut g = gate.lock().unwrap(); g.look = on && g.mode == Mode::Shut },
            Ok(Do::Camera { id }) => if cameras.contains_key(&id) { gate.lock().unwrap().on = id },
            Ok(Do::Banner { svg }) => if let Some(b) = main.pipe.by_name("banner") { b.set_property("data", if svg.is_empty() { EMPTY } else { &svg }) },
            Ok(Do::Gain { db }) => if let Some(v) = main.pipe.by_name("gain") { v.set_property("volume", 10f64.powf(db.clamp(-24.0, 24.0) / 20.0)) },
            Ok(Do::Server { to }) => *server.lock().unwrap() = to,
            Ok(Do::Quit) => break,
            Ok(Do::Open(_)) => {}
            Err(e) => say.send(Event::Trouble { what: format!("A command could not be read: {e}") })?,
        }
    }
    // Told to stop, or the station is gone: finish the recording either way,
    // and don't stand still over anything that hangs.
    thread::spawn(|| { thread::sleep(Duration::from_secs(10)); leave(4) });
    let _ = change(Mode::Shut, &gate, &main, &setup, &mixer, &say);
    stop.store(true, Ordering::Relaxed);
    for t in threads { let _ = t.join(); }
    let _ = (look_pipe.set_state(gst::State::Null), main.pipe.set_state(gst::State::Null));
    Ok(())
}

/// Has the recording written to the disk itself every second: a computer that
/// loses power loses what the system was still holding.
fn to_disk(gate: Shared, stop: Arc<AtomicBool>) -> thread::JoinHandle<()> {
    thread::spawn(move || while !stop.load(Ordering::Relaxed) {
        thread::sleep(Duration::from_secs(1));
        let path = gate.lock().unwrap().file.as_ref().map(|(_, p, _)| p.clone());
        if let Some(f) = path.and_then(|p| std::fs::OpenOptions::new().append(true).open(p).ok()) { let _ = f.sync_data(); }
    })
}

/// Reports loudness, and what goes wrong.  When the main pipeline itself
/// fails the program ends, and the station starts it again.
fn watch(main: &Main, gate: &Shared, say: &Say, stop: &Arc<AtomicBool>) -> thread::JoinHandle<()> {
    let (bus, gate, say, stop) = (main.pipe.bus(), gate.clone(), say.clone(), stop.clone());
    thread::spawn(move || {
        let Some(bus) = bus else { return };
        let (mut input, mut full) = (-90.0, false);
        while !stop.load(Ordering::Relaxed) {
            let failed = gate.lock().unwrap().file.as_ref().and_then(|(f, ..)| f.failed());
            if let (Some(why), false) = (failed, full) { full = true; let _ = say.send(Event::Trouble { what: format!("The recording stopped: {why}") }); }
            let Some(m) = bus.timed_pop_filtered(gst::ClockTime::from_mseconds(100), &[gst::MessageType::Element, gst::MessageType::Error]) else { continue };
            match m.view() {
                gst::MessageView::Error(e) => {
                    let _ = say.send(Event::Trouble { what: format!("Picture and sound start again: {}", e.error()) });
                    thread::sleep(Duration::from_millis(200));
                    leave(3);
                }
                gst::MessageView::Element(e) => {
                    let Some(s) = e.structure().filter(|s| s.name() == "level") else { continue };
                    let Some(rms) = s.get::<gst::glib::ValueArray>("rms").ok().and_then(|a| a.first().and_then(|v| v.get::<f64>().ok())) else { continue };
                    let rms = if rms.is_finite() { rms.max(-90.0) } else { -90.0 };
                    if m.src().is_some_and(|s| s.name() == "input") { input = rms } else if !gate.lock().unwrap().look { let _ = say.try_send(Event::Level { input, speech: rms }); }
                }
                _ => {}
            }
        }
    })
}

/// End at once.  An ordinary exit runs the graphics driver's own ending while
/// pictures are still on their way through it, and that can hang for good.
fn leave(code: i32) -> ! { signal_hook::low_level::exit(code) }

fn main() {
    // `--devices` says which cameras and microphones this computer has.
    if std::env::args().any(|a| a == "--devices") {
        gst::init().map_err(Into::into).and_then(|()| devices()).map_or_else(|e| eprintln!("{e:#}"), |d| println!("{d}"));
        leave(0);
    }
    // `--check` says what is missing, a line each, and nothing when all is there.
    if std::env::args().any(|a| a == "--check") {
        let all = gst::init().map_or_else(|e| vec![e.to_string()], |_| { let mut m = missing();
            // Needed for cameras on the network, and only there.
            for d in ["avdec_h264", "avdec_h265", "rtspsrc"] { if gst::ElementFactory::find(d).is_none() { m.push(format!("{d}, for network cameras")) } }
            m.extend(encoder(3000).err().map(|e| e.to_string())); m });
        for m in &all { println!("{m}") }
        std::process::exit(i32::from(!all.is_empty()));
    }
    let (say, said) = mpsc::sync_channel::<Event>(256);
    let writer = thread::spawn(move || {
        let mut out = std::io::stdout().lock();
        for e in said { if serde_json::to_writer(&mut out, &e).is_err() || out.write_all(b"\n").and_then(|_| out.flush()).is_err() { break } }
    });
    let result = work(say.clone());
    if let Err(e) = &result { let _ = say.send(Event::Trouble { what: format!("{e:#}") }); }
    drop(say);
    // The writer ends once every thread that speaks has; do not wait for one that hangs.
    let until = Instant::now() + Duration::from_secs(2);
    while !writer.is_finished() && Instant::now() < until { thread::sleep(Duration::from_millis(10)) }
    leave(if result.is_ok() { 0 } else { 1 });
}
