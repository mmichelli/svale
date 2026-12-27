//! A meeting while it is sent: the packager's parts, held in memory, and the
//! low-latency HLS playlist over them.  What viewers fetch never changes
//! once it has a name, so any cache may keep it.
use axum::body::Bytes;
use std::{collections::VecDeque, fmt::Write, path::PathBuf, process::Stdio, sync::{Arc, Mutex}, time::Duration};
use svale_core::media::Packed;
use tokio::{io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader}, sync::watch};

/// How many segments are kept: a minute.
const KEPT: usize = 30;
/// A segment never gets longer than this; the chamber puts a keyframe every two seconds.
const MOST_MS: u64 = 4000;

struct Part { bytes: Bytes, ms: u64, first: bool }
struct Segment { n: u64, at_ms: u64, begin: usize, new: bool, parts: Vec<Part>, done: bool }
#[derive(Default)]
struct Inner { begins: Vec<Bytes>, segments: VecDeque<Segment>, next: u64, fresh: bool, gone_breaks: u64 }

pub struct Live {
    /// Part of every name, so that names are never used again after a restart.
    pub run: String,
    began: u64,
    inner: Mutex<Inner>,
    /// The newest segment and how many parts it has.
    head: watch::Sender<(u64, usize)>,
    stop: watch::Sender<bool>,
}

/// How the packager says that a room stopped sending, which is nothing to tell of.
const USUAL: [&str; 2] = ["stopped", "the room stopped sending"];

impl Live {
    pub fn new(run: String, began: u64) -> Arc<Live> { Arc::new(Live { run, began, inner: Mutex::default(), head: watch::channel((0, 0)).0, stop: watch::channel(false).0 }) }

    /// Run the packager until told to stop, starting it again when it falls.
    pub async fn receive(self: Arc<Live>, packager: PathBuf, port: u16, passphrase: String) {
        let mut stop = self.stop.subscribe();
        while !*stop.borrow() {
            tokio::select! {
                r = self.once(&packager, port, &passphrase) => if let Err(e) = r { eprintln!("svale-relay: the packager on port {port}: {e}") },
                _ = stop.wait_for(|s| *s) => return,
            }
            tokio::time::sleep(Duration::from_secs(1)).await;
        }
    }
    pub fn stop(&self) { self.stop.send_replace(true); }

    async fn once(&self, packager: &PathBuf, port: u16, passphrase: &str) -> std::io::Result<()> {
        let mut child = tokio::process::Command::new(packager).stdin(Stdio::piped()).stdout(Stdio::piped()).kill_on_drop(true).spawn()?;
        let (Some(mut input), Some(out)) = (child.stdin.take(), child.stdout.take()) else { return Ok(()) };
        input.write_all(format!("{}\n", serde_json::json!({"port": port, "passphrase": passphrase})).as_bytes()).await?;
        let mut out = BufReader::new(out);
        let (mut line, mut last) = (String::new(), String::new());
        loop {
            line.clear();
            if out.read_line(&mut line).await? == 0 { return Ok(()) }
            let e: Packed = serde_json::from_str(&line)?;
            // Why the room's picture is not taken in, once for each reason: the packager tries again by itself.
            if let Packed::Ended { why } = &e {
                if *why != last && !USUAL.contains(&why.as_str()) { eprintln!("svale-relay: the meeting on port {port} can't be received: {why}") }
                last.clone_from(why);
            }
            let mut bytes = Vec::new();
            if let Packed::Header { bytes: n } | Packed::Part { bytes: n, .. } = &e {
                if *n > 64 << 20 { return Err(std::io::Error::other("a part that is far too large")) }
                bytes.resize(*n, 0);
                out.read_exact(&mut bytes).await?;
            }
            self.take(e, bytes.into());
        }
    }

    pub fn take(&self, e: Packed, bytes: Bytes) {
        let mut i = self.inner.lock().unwrap();
        match e {
            Packed::Header { .. } => { i.begins.push(bytes); i.fresh = true; if let Some(s) = i.segments.back_mut() { s.done = true } }
            Packed::Part { at_ms, ms, first, .. } => {
                if i.begins.is_empty() { return }
                let long = i.segments.back().is_some_and(|s| s.parts.iter().map(|p| p.ms).sum::<u64>() + ms > MOST_MS);
                if first || i.fresh || long || i.segments.back().is_none_or(|s| s.done) {
                    if let Some(s) = i.segments.back_mut() { s.done = true }
                    let (n, begin, new) = (i.next, i.begins.len() - 1, i.fresh && i.next > 0);
                    i.next += 1; i.fresh = false;
                    i.segments.push_back(Segment { n, at_ms, begin, new, parts: Vec::new(), done: false });
                    if i.segments.len() > KEPT { if let Some(s) = i.segments.pop_front() { i.gone_breaks += u64::from(s.new) } }
                }
                if let Some(s) = i.segments.back_mut() { s.parts.push(Part { bytes, ms, first }) }
            }
            Packed::Ended { .. } => if let Some(s) = i.segments.back_mut() { s.done = true },
            Packed::Listening => {}
        }
        let head = i.segments.back().map_or((0, 0), |s| (s.n, s.parts.len()));
        drop(i);
        self.head.send_replace(head);
    }

    /// Wait until segment `n` has part `p` (or is whole, without one), but not for long.
    pub async fn wait(&self, n: u64, p: Option<usize>) {
        let mut h = self.head.subscribe();
        let there = move |&(hn, hp): &(u64, usize)| hn > n || p.is_some_and(|p| hn == n && hp > p);
        let _ = tokio::time::timeout(Duration::from_secs(6), h.wait_for(there)).await;
    }
    pub fn head(&self) -> (u64, usize) { *self.head.borrow() }
    pub fn empty(&self) -> bool { self.inner.lock().unwrap().segments.is_empty() }

    pub fn playlist(&self) -> String {
        let i = self.inner.lock().unwrap();
        let first = i.segments.front().map_or(0, |s| s.n);
        let mut o = format!("#EXTM3U\n#EXT-X-VERSION:9\n#EXT-X-TARGETDURATION:{}\n#EXT-X-SERVER-CONTROL:CAN-BLOCK-RELOAD=YES,PART-HOLD-BACK=2.4,HOLD-BACK=12\n#EXT-X-PART-INF:PART-TARGET=0.56\n#EXT-X-MEDIA-SEQUENCE:{first}\n#EXT-X-DISCONTINUITY-SEQUENCE:{}\n", MOST_MS / 1000, i.gone_breaks);
        let (mut begin, count) = (None, i.segments.len());
        for (k, s) in i.segments.iter().enumerate() {
            if s.new { o += "#EXT-X-DISCONTINUITY\n" }
            if begin != Some(s.begin) { begin = Some(s.begin); let _ = writeln!(o, "#EXT-X-MAP:URI=\"{}/i{}.mp4\"", self.run, s.begin); }
            let _ = writeln!(o, "#EXT-X-PROGRAM-DATE-TIME:{}", iso(self.began + s.at_ms));
            if k + 3 >= count { for (j, p) in s.parts.iter().enumerate() {
                let _ = writeln!(o, "#EXT-X-PART:DURATION={:.3},URI=\"{}/s{}.{j}.mp4\"{}", p.ms as f64 / 1000.0, self.run, s.n, if p.first { ",INDEPENDENT=YES" } else { "" });
            } }
            if s.done { let _ = writeln!(o, "#EXTINF:{:.3},\n{}/s{}.mp4", s.parts.iter().map(|p| p.ms).sum::<u64>() as f64 / 1000.0, self.run, s.n); }
        }
        o
    }

    /// `i0.mp4`, `s12.mp4` or `s12.3.mp4`.
    pub fn file(&self, name: &str) -> Option<Bytes> {
        let name = name.strip_suffix(".mp4")?;
        let i = self.inner.lock().unwrap();
        if let Some(k) = name.strip_prefix('i') { return i.begins.get(k.parse::<usize>().ok()?).cloned() }
        let (n, part) = match name.strip_prefix('s')?.split_once('.') { Some((n, p)) => (n, Some(p.parse::<usize>().ok()?)), None => (name.strip_prefix('s')?, None) };
        let n: u64 = n.parse().ok()?;
        let s = i.segments.iter().find(|s| s.n == n)?;
        match part {
            Some(p) => s.parts.get(p).map(|p| p.bytes.clone()),
            None => s.done.then(|| s.parts.iter().flat_map(|p| p.bytes.iter().copied()).collect::<Vec<u8>>().into()),
        }
    }
}

/// Milliseconds since 1970 as `2026-12-25T12:00:00.000Z`.
pub fn iso(ms: u64) -> String {
    let (d, t) = ((ms / 86_400_000) as i64, ms % 86_400_000);
    let z = d + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (day, month) = (doy - (153 * mp + 2) / 5 + 1, if mp < 10 { mp + 3 } else { mp - 9 });
    format!("{:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}.{:03}Z", yoe + era * 400 + i64::from(month <= 2), t / 3_600_000, t / 60_000 % 60, t / 1000 % 60, t % 1000)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn part(at_ms: u64, first: bool) -> Packed { Packed::Part { at_ms, ms: 500, first, bytes: 1 } }

    #[test]
    fn times_are_written_as_the_standard_has_them() {
        assert_eq!(iso(1_798_200_000_123), "2026-12-25T12:00:00.123Z");
        assert_eq!(iso(951_782_400_000), "2000-02-29T00:00:00.000Z");
    }

    #[test]
    fn a_closed_session_leaves_a_break_and_nothing_is_named_twice() {
        let l = Live::new("r1".into(), 0);
        for round in 0..2u64 {
            l.take(Packed::Header { bytes: 1 }, Bytes::from_static(b"h"));
            for k in 0..6 { l.take(part(round * 100_000 + k * 500, k % 4 == 0), Bytes::from(vec![k as u8])); }
            l.take(Packed::Ended { why: String::new() }, Bytes::new());
        }
        let p = l.playlist();
        assert_eq!((p.matches("#EXT-X-DISCONTINUITY\n").count(), p.matches("#EXT-X-MAP").count(), p.matches("#EXTINF").count()), (1, 2, 4));
        assert!(p.contains("#EXT-X-PROGRAM-DATE-TIME:1970-01-01T00:01:40.000Z"), "{p}");
        assert_eq!(l.file("s0.mp4").unwrap(), Bytes::from_static(&[0, 1, 2, 3]));
        assert_eq!(l.file("s2.1.mp4").unwrap(), Bytes::from_static(&[1]));
        for bad in ["s9.mp4", "../s0.mp4", "s0", "i7.mp4", "s0.9.mp4", ""] { assert!(l.file(bad).is_none(), "{bad}") }
    }
}
