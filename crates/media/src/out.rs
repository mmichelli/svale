//! What leaves the main pipeline: a recording, or the stream to the server.
//! Each is a pipeline of its own, begun at a keyframe.
use anyhow::{Context, Result};
use gst::prelude::*;
use std::{path::{Path, PathBuf}, time::Duration};
use svale_core::media::Server;

pub struct Out { pipe: gst::Pipeline, video: gst_app::AppSrc, sound: gst_app::AppSrc, begun: Option<gst::ClockTime>, from: gst::ClockTime, zero: bool }

fn src(caps: &str, most: u64) -> Result<gst_app::AppSrc> {
    let s = gst_app::AppSrc::builder().caps(&caps.parse::<gst::Caps>()?).format(gst::Format::Time).is_live(true).max_bytes(most).build();
    s.set_property_from_str("leaky-type", "downstream");
    Ok(s)
}

impl Out {
    fn new(from: gst::ClockTime, zero: bool, most: u64, tail: &[gst::Element]) -> Result<Out> {
        let pipe = gst::Pipeline::new();
        let video = src("video/x-h264,stream-format=byte-stream,alignment=au", most)?;
        let sound = src("audio/mpeg,mpegversion=4,stream-format=adts,framed=true,rate=48000,channels=1", most)?;
        let (vp, ap) = (gst::ElementFactory::make("h264parse").property("config-interval", -1i32).build()?, gst::ElementFactory::make("aacparse").build()?);
        let (vq, aq) = (gst::ElementFactory::make("queue").build()?, gst::ElementFactory::make("queue").build()?);
        pipe.add_many([video.upcast_ref(), sound.upcast_ref(), &vp, &ap, &vq, &aq])?;
        for t in tail { pipe.add(t)? }
        gst::Element::link_many([video.upcast_ref(), &vp, &vq, &tail[0]])?;
        gst::Element::link_many([sound.upcast_ref(), &ap, &aq, &tail[0]])?;
        gst::Element::link_many(tail)?;
        Ok(Out { pipe, video, sound, begun: None, from, zero })
    }

    pub fn file(path: &Path, from: gst::ClockTime) -> Result<Out> {
        let mux = gst::ElementFactory::make("mp4mux").property("fragment-duration", 1000u32).build()?;
        let sink = gst::ElementFactory::make("filesink").property("location", path.to_str().context("the name can't be written")?).property("async", false).property("sync", false).property_from_str("buffer-mode", "unbuffered").build()?;
        let out = Out::new(from, true, 64 << 20, &[mux, sink])?;
        out.pipe.set_state(gst::State::Playing).with_context(|| format!("{} can't be written", path.display()))?;
        Ok(out)
    }

    /// The times are the stream's own, so that captions can be laid beside it.
    pub fn stream(to: &Server, from: gst::ClockTime) -> Result<Out> {
        let mux = gst::ElementFactory::make("mpegtsmux").property("alignment", 7i32).build()?;
        let sink = gst::ElementFactory::make("srtsink").name("srt").property("uri", format!("srt://{}", to.address)).property_from_str("mode", "caller")
            .property("streamid", &to.stream_id).property("passphrase", &to.passphrase).property_from_str("pbkeylen", "32")
            .property("latency", 500i32).property("wait-for-connection", false).property("auto-reconnect", false).property("async", false).property("sync", false).build()?;
        let out = Out::new(from, false, 4 << 20, &[mux, sink])?;
        out.pipe.set_state(gst::State::Playing).context("the server can't be reached")?;
        Ok(out)
    }

    pub fn push(&mut self, video: bool, b: &gst::Buffer) {
        let Some(pts) = b.pts() else { return };
        if self.begun.is_none() {
            if !video || pts < self.from || b.flags().contains(gst::BufferFlags::DELTA_UNIT) { return }
            self.begun = Some(pts);
        }
        let begun = self.begun.unwrap_or_default();
        if pts < begun { return }
        let mut b = b.copy();
        if self.zero {
            let b = b.make_mut();
            b.set_pts(pts - begun);
            b.set_dts(b.dts().map(|d| d.saturating_sub(begun)));
        }
        let _ = if video { self.video.push_buffer(b) } else { self.sound.push_buffer(b) };
    }

    pub fn begun(&self) -> Option<gst::ClockTime> { self.begun }

    /// What went wrong, if anything has.
    pub fn failed(&self) -> Option<String> {
        let m = self.pipe.bus()?.pop_filtered(&[gst::MessageType::Error])?;
        match m.view() { gst::MessageView::Error(e) => Some(e.error().to_string()), _ => None }
    }

    /// How many packets the server has said it received.
    pub fn acked(&self) -> i32 {
        let Some(sink) = self.pipe.by_name("srt") else { return 0 };
        let stats = sink.property::<gst::Structure>("stats");
        if std::env::var_os("SVALE_DEBUG").is_some() { eprintln!("{stats}") }
        stats.get("packet-ack-received").unwrap_or(0)
    }

    /// Finish it.  Whether it was finished as it should.
    pub fn end(self) -> bool {
        let _ = (self.video.end_of_stream(), self.sound.end_of_stream());
        let done = self.begun.is_some() && self.pipe.bus().and_then(|b| b.timed_pop_filtered(gst::ClockTime::from_seconds(5), &[gst::MessageType::Eos, gst::MessageType::Error]))
            .is_some_and(|m| m.type_() == gst::MessageType::Eos);
        let _ = self.pipe.set_state(gst::State::Null);
        done
    }
    /// Stop at once.
    pub fn cut(self) { let _ = self.pipe.set_state(gst::State::Null); }
}

/// A name that is not taken: a recording is never written over.
pub fn free(folder: &Path, meeting: &str) -> PathBuf {
    let safe: String = meeting.chars().map(|c| if c.is_alphanumeric() || c == '-' { c } else { '-' }).collect();
    (1..).map(|i| folder.join(format!("{safe}-{i:03}.mp4"))).find(|p| !p.exists()).expect("a free name")
}
pub const RETRY: Duration = Duration::from_secs(3);
/// A server that has acknowledged nothing for this long is gone.
pub const SILENT: Duration = Duration::from_secs(4);
