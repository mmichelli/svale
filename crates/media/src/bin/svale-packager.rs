//! The server's helper for one live meeting: receives the chamber's encrypted
//! stream and hands it on in half-second parts (CMAF), on standard output.
//!
//!   {"port":9001,"passphrase":"..."}      (one line on standard input)
//!
//! The times are the meeting's own, as the chamber wrote them.  It ends when
//! its input closes.
use anyhow::{Context, Result};
use gst::prelude::*;
use std::{io::{BufRead, Write}, sync::{atomic::{AtomicBool, Ordering}, Arc, Mutex}, thread, time::Duration};
use svale_core::media::Packed;

fn say(e: &Packed, bytes: &[u8]) {
    let mut out = std::io::stdout().lock();
    let line = serde_json::to_string(e).unwrap_or_default();
    if writeln!(out, "{line}").and_then(|_| out.write_all(bytes)).and_then(|_| out.flush()).is_err() { std::process::exit(0) }
}

/// The time the chamber's muxer gives the meeting's first moment, and where its clock begins again.
const TS_BASE_MS: u64 = 3600 * 1000;
const TS_ROUND: u64 = 1 << 33;

/// The first picture's own time, in the 90 kHz of the stream, if it begins in these packets.
fn first_picture(packets: &[u8]) -> Option<u64> {
    packets.as_chunks::<188>().0.iter().find_map(|p| {
        if p[0] != 0x47 || p[1] & 0x40 == 0 || p[3] & 0x10 == 0 { return None }
        let from = 4 + if p[3] & 0x20 != 0 { 1 + p[4] as usize } else { 0 };
        let pes = p.get(from..from + 14)?;
        // A video packet with a presentation time.
        if pes[..3] != [0, 0, 1] || pes[3] & 0xf0 != 0xe0 || pes[7] & 0x80 == 0 { return None }
        let b = |i: usize| u64::from(pes[i]);
        Some((b(9) >> 1 & 7) << 30 | b(10) << 22 | (b(11) >> 1) << 15 | b(12) << 7 | b(13) >> 1)
    })
}
fn meeting_ms(ticks: u64) -> u64 { ((ticks + TS_ROUND - TS_BASE_MS * 90) % TS_ROUND) / 90 }

/// The meeting's time of the first picture, and the pipeline's time for the same one.
#[derive(Default)]
struct Begun { meeting: Option<u64>, here: Option<u64> }

fn once(port: u64, passphrase: &str, stop: &AtomicBool) -> Result<String> {
    let pipe = gst::Pipeline::new();
    let make = gst::ElementFactory::make;
    let src = make("srtsrc").property("uri", format!("srt://0.0.0.0:{port}?mode=listener"))
        .property("passphrase", passphrase).property_from_str("pbkeylen", "32").property("latency", 500i32).property("keep-listening", false).build()?;
    let demux = make("tsdemux").build()?;
    let mux = make("isofmp4mux").property("fragment-duration", gst::ClockTime::from_seconds(2)).property("chunk-duration", gst::ClockTime::from_mseconds(500)).build()?;
    let sink = gst_app::AppSink::builder().sync(false).buffer_list(true).build();
    pipe.add_many([&src, &demux, &mux, sink.upcast_ref()])?;
    src.link(&demux)?;
    mux.link(&sink)?;
    let begun = Arc::new(Mutex::new(Begun::default()));

    let b = begun.clone();
    demux.static_pad("sink").context("no pad")?.add_probe(gst::PadProbeType::BUFFER, move |_, info| {
        let mut b = b.lock().unwrap();
        if b.meeting.is_none() { b.meeting = info.buffer().and_then(|x| x.map_readable().ok()).and_then(|m| first_picture(&m)).map(meeting_ms) }
        gst::PadProbeReturn::Ok
    });

    // Both inputs of the muxer are there from the start, so that it waits for both.
    let inputs: Vec<gst::Pad> = ["video", "sound"].iter().map(|kind| -> Result<gst::Pad> {
        let video = *kind == "video";
        let all = [make("queue").property("max-size-time", 5_000_000_000u64).build()?, make(if video { "h264parse" } else { "aacparse" }).build()?,
            make("capsfilter").property("caps", (if video { "video/x-h264,stream-format=avc,alignment=au" } else { "audio/mpeg,stream-format=raw" }).parse::<gst::Caps>()?).build()?];
        for e in &all { pipe.add(e)? }
        gst::Element::link_many(&all)?;
        all[2].link(&mux)?;
        if video {
            let b = begun.clone();
            all[0].static_pad("sink").context("no pad")?.add_probe(gst::PadProbeType::BUFFER, move |_, info| {
                if let Some(pts) = info.buffer().and_then(|x| x.pts()) { b.lock().unwrap().here.get_or_insert(pts.mseconds()); }
                gst::PadProbeReturn::Ok
            });
        }
        all[0].static_pad("sink").context("no pad")
    }).collect::<Result<_>>()?;
    demux.connect_pad_added(move |_, pad| {
        let kind = pad.current_caps().and_then(|c| c.structure(0).map(|s| s.name().to_string())).unwrap_or_default();
        let to = if kind == "video/x-h264" { &inputs[0] } else if kind == "audio/mpeg" { &inputs[1] } else { return };
        if !to.is_linked() { let _ = pad.link(to); }
    });

    let b = begun;
    sink.set_callbacks(gst_app::AppSinkCallbacks::builder().new_sample(move |s| {
        let sample = s.pull_sample().map_err(|_| gst::FlowError::Eos)?;
        let Some(list) = sample.buffer_list() else { return Ok(gst::FlowSuccess::Ok) };
        let Some(head) = list.get(0) else { return Ok(gst::FlowSuccess::Ok) };
        let header = head.flags().contains(gst::BufferFlags::HEADER | gst::BufferFlags::DISCONT);
        let from = usize::from(header);
        if header { if let Ok(m) = head.map_readable() { say(&Packed::Header { bytes: m.len() }, &m) } }
        let mut bytes = Vec::new();
        for x in list.iter().skip(from) { if let Ok(m) = x.map_readable() { bytes.extend_from_slice(&m) } }
        let Some(x) = list.get(from) else { return Ok(gst::FlowSuccess::Ok) };
        let b = b.lock().unwrap();
        let time = |t: gst::ClockTime| sample.segment().and_then(|s| s.downcast_ref::<gst::ClockTime>()?.to_running_time(t)).unwrap_or(t);
        let pts = time(x.pts().unwrap_or_default()).mseconds();
        let at_ms = (pts + b.meeting.unwrap_or(0)).saturating_sub(b.here.unwrap_or(pts));
        say(&Packed::Part { at_ms, ms: x.duration().unwrap_or_default().mseconds(), first: !x.flags().contains(gst::BufferFlags::DELTA_UNIT), bytes: bytes.len() }, &bytes);
        Ok(gst::FlowSuccess::Ok)
    }).build());

    struct Off(gst::Pipeline);
    impl Drop for Off { fn drop(&mut self) { let _ = self.0.set_state(gst::State::Null); } }
    let pipe = Off(pipe);
    pipe.0.set_state(gst::State::Playing).with_context(|| format!("port {port} can't be opened"))?;
    say(&Packed::Listening, &[]);
    let bus = pipe.0.bus().context("no bus")?;
    loop {
        if stop.load(Ordering::Relaxed) { return Ok("stopped".into()) }
        let Some(m) = bus.timed_pop_filtered(gst::ClockTime::from_mseconds(100), &[gst::MessageType::Error, gst::MessageType::Eos]) else { continue };
        return Ok(match m.view() { gst::MessageView::Error(e) => e.error().to_string(), _ => "the room stopped sending".into() });
    }
}

/// What this computer's GStreamer lacks for taking a meeting in, by the package each part comes in.
fn missing() -> Vec<String> {
    let needs: [(&str, &[&str]); 4] = [("core", &["queue", "capsfilter"]), ("good plugins", &["aacparse"]), ("bad plugins", &["srtsrc", "tsdemux", "h264parse"]),
        ("Rust plugins, gst-plugins-rs", &["isofmp4mux"])];
    needs.iter().filter_map(|(package, parts)| {
        let gone: Vec<&str> = parts.iter().copied().filter(|p| gst::ElementFactory::find(p).is_none()).collect();
        (!gone.is_empty()).then(|| format!("{} (in GStreamer's {package})", gone.join(", ")))
    }).collect()
}

fn main() -> Result<()> {
    // `--check` says what is missing, a line each, and nothing when all is there.
    if std::env::args().any(|a| a == "--check") {
        let all = gst::init().map_or_else(|e| vec![e.to_string()], |_| missing());
        for m in &all { println!("{m}") }
        std::process::exit(i32::from(!all.is_empty()));
    }
    let mut lines = std::io::stdin().lock().lines();
    let Some(first) = lines.next() else { return Ok(()) };
    let v: serde_json::Value = serde_json::from_str(&first?)?;
    let (port, pass) = (v["port"].as_u64().context("no port")?, v["passphrase"].as_str().context("no passphrase")?.to_string());
    gst::init()?;
    let stop = Arc::new(AtomicBool::new(false));
    let s = stop.clone();
    let t = thread::spawn(move || while !s.load(Ordering::Relaxed) {
        let why = once(port, &pass, &s).unwrap_or_else(|e| format!("{e:#}"));
        say(&Packed::Ended { why }, &[]);
        thread::sleep(Duration::from_millis(200));
    });
    for l in lines { if l.is_err() { break } }
    stop.store(true, Ordering::Relaxed);
    let _ = t.join();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_time_is_read_from_the_stream() {
        let ticks: u64 = (TS_BASE_MS + 500_240) * 90;
        let mut p = [0xffu8; 188];
        p[..5].copy_from_slice(&[0x47, 0x41, 0, 0x30, 7]);
        p[12..26].copy_from_slice(&[0, 0, 1, 0xe0, 0, 0, 0x80, 0x80, 5, 0x21 | (ticks >> 30 << 1) as u8, (ticks >> 22) as u8, (ticks >> 14) as u8 | 1, (ticks >> 7) as u8, (ticks << 1) as u8 | 1]);
        assert_eq!(first_picture(&p).map(meeting_ms), Some(500_240));
        p[15] = 0xc0; // sound
        assert_eq!(first_picture(&p), None);
        // A day and more in, the stream's clock has begun again.
        assert!(meeting_ms(((TS_BASE_MS + 100_000_000) * 90) % TS_ROUND).abs_diff(100_000_000 % (TS_ROUND / 90)) <= 1);
    }
}
