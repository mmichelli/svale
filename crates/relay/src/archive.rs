//! After the meeting: the finished video, made of all the chamber's own
//! recordings, and what goes when it has been kept long enough.
//!
//! A passage that is taken out goes from the video, the captions, the search
//! and the agenda's links at the same moment: from then on the old video is
//! not served, and the new one is made without it.
use crate::{db::{now, Row}, Shared};
use std::{path::Path, time::Duration};
use tokio::process::Command;

/// Taken out as well on either side of a passage, so that no sound of it is left in the packets around it.
const MARGIN_MS: u64 = 1000;
/// How long what has happened can be asked for, and is tried sent.
const MONTH_MS: u64 = 30 * 24 * 3600 * 1000;

pub fn video(dir: &Path, no: i64) -> std::path::PathBuf { dir.join(format!("master-{no}.mp4")) }

pub async fn work(app: Shared) {
    let mut failed = std::collections::HashMap::<String, (u32, tokio::time::Instant)>::new();
    loop {
        for m in app.db.unmade().unwrap_or_default() {
            if failed.get(&m.id).is_some_and(|(n, at)| at.elapsed() < Duration::from_secs(5 << (*n).min(9))) { continue }
            let dir = app.data.join("meetings").join(&m.id);
            match make(&dir, &m).await {
                Ok(spans) => {
                    failed.remove(&m.id);
                    match app.db.made(&m, &spans) {
                        // Another passage was taken out meanwhile: this one is not to be seen.
                        Ok(false) => { let _ = std::fs::remove_file(video(&dir, m.cut_no)); }
                        Ok(true) => for no in 0..m.cut_no { let _ = std::fs::remove_file(video(&dir, no)); },
                        Err(e) => eprintln!("svale-relay: {}: {e}", m.id),
                    }
                }
                Err(e) => { eprintln!("svale-relay: the video of {} can't be made: {e}", m.id); failed.entry(m.id).and_modify(|f| *f = (f.0 + 1, tokio::time::Instant::now())).or_insert((0, tokio::time::Instant::now())); }
            }
        }
        if let Err(e) = app.db.forget_events(now().saturating_sub(MONTH_MS)) { eprintln!("svale-relay: old messages can't be cleared: {e}") }
        for id in app.db.outlived(now()).unwrap_or_default() {
            // The rows go first: what nobody can find any more may lie there until the next round.
            if let Err(e) = app.db.forget(&id) { eprintln!("svale-relay: {id}: {e}"); continue }
            if let Err(e) = std::fs::remove_dir_all(app.data.join("meetings").join(&id)) { eprintln!("svale-relay: {id} was forgotten, but its files are still there: {e}") }
        }
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
}

async fn probe(dir: &Path, args: &[&str], file: &str) -> Result<String, String> {
    let out = Command::new("ffprobe").current_dir(dir).args(["-v", "error"]).args(args).args(["-of", "csv=p=0", file]).kill_on_drop(true).output().await.map_err(|e| format!("ffprobe: {e}"))?;
    if !out.status.success() { return Err(format!("ffprobe: {}", String::from_utf8_lossy(&out.stderr).trim())) }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}
fn ms(s: &str) -> Option<u64> { s.trim().trim_end_matches(',').parse::<f64>().ok().map(|s| (s * 1000.0) as u64) }

/// What stays of a recording from `at` and `long`, without the cuts.  It can
/// only begin again at a keyframe.  Times are the recording's own.
fn stays(at: u64, long: u64, cuts: &[(u64, u64)], keys: &[u64]) -> Vec<(u64, u64)> {
    let mut cuts: Vec<(u64, u64)> = cuts.iter().map(|(a, b)| (a.saturating_sub(at + MARGIN_MS), (b + MARGIN_MS).saturating_sub(at))).filter(|(a, b)| *b > 0 && *a < long).collect();
    cuts.sort_unstable();
    let (mut out, mut from) = (Vec::new(), 0);
    for (a, b) in cuts {
        // A cut that began before the recording did.
        if a > from { out.push((from, a)) }
        from = from.max(keys.iter().copied().find(|k| *k >= b).unwrap_or(long));
    }
    if from < long { out.push((from, long)) }
    out
}

async fn make(dir: &Path, m: &Row) -> Result<Vec<(u64, u64, u64)>, String> {
    let (mut list, mut spans, mut so_far) = (String::from("ffconcat version 1.0\n"), Vec::new(), 0);
    for (file, at) in &m.files {
        let long = ms(&probe(dir, &["-show_entries", "format=duration"], file).await?).ok_or("a recording has no length")?;
        let keys: Vec<u64> = if m.cuts.is_empty() { vec![] } else {
            probe(dir, &["-select_streams", "v:0", "-skip_frame", "nokey", "-show_entries", "frame=pts_time"], file).await?.lines().filter_map(ms).map(|k| k + 1).collect()
        };
        for (a, b) in stays(*at, long, &m.cuts, &keys) {
            list += &format!("file '{file}'\n");
            if a > 0 { list += &format!("inpoint {:.3}\n", a as f64 / 1000.0) }
            if b < long { list += &format!("outpoint {:.3}\n", b as f64 / 1000.0) }
            spans.push((at + a, so_far, b - a));
            so_far += b - a;
        }
    }
    if spans.is_empty() { return Ok(spans) }
    let name = format!("list-{}.txt", m.cut_no);
    std::fs::write(dir.join(&name), list).map_err(|e| e.to_string())?;
    let part = format!("master-{}.part", m.cut_no);
    let out = Command::new("ffmpeg").current_dir(dir).args(["-nostdin", "-v", "error", "-f", "concat", "-i", &name, "-map", "0:v:0", "-map", "0:a:0", "-c", "copy", "-movflags", "+faststart", "-f", "mp4", "-y", &part])
        .kill_on_drop(true).output().await.map_err(|e| format!("ffmpeg: {e}"))?;
    if !out.status.success() { return Err(format!("ffmpeg: {}", String::from_utf8_lossy(&out.stderr).trim().chars().take(400).collect::<String>())) }
    std::fs::File::open(dir.join(&part)).and_then(|f| f.sync_all()).and_then(|_| std::fs::rename(dir.join(&part), video(dir, m.cut_no))).map_err(|e| e.to_string())?;
    let _ = std::fs::remove_file(dir.join(&name));
    Ok(spans)
}

/// Where a moment of the meeting is in the video; what lies in a pause or a cut is where it goes on.
pub fn in_video(spans: &[(u64, u64, u64)], at: u64) -> Option<u64> {
    spans.iter().find(|(from, _, long)| at < from + long).map(|(from, there, _)| there + at.saturating_sub(*from))
}
pub fn is_cut(cuts: &[(u64, u64)], from: u64, to: u64) -> bool { cuts.iter().any(|(a, b)| from < *b && to > *a) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn nothing_of_a_passage_stays() {
        let keys: Vec<u64> = (0..30).map(|k| k * 2000).collect();
        // The recording begins at 100 s and is a minute long.
        for (a, b) in [(110_000, 115_000), (90_000, 101_000), (150_000, 170_000), (100_000, 160_000), (110_500, 110_600)] {
            for (from, to) in stays(100_000, 60_000, &[(a, b)], &keys) {
                assert!(to <= from || 100_000 + to < a || 100_000 + from > b, "{a}-{b}: {from}-{to} stays");
                assert!(from == 0 || keys.contains(&from));
            }
        }
        assert_eq!(stays(100_000, 60_000, &[(10, 20), (300_000, 300_001)], &keys), [(0, 60_000)]);
        assert_eq!(stays(100_000, 60_000, &[(110_000, 115_000), (112_000, 130_000)], &keys), [(0, 9_000), (32_000, 60_000)]);
    }
    #[test]
    fn a_moment_is_found_in_the_video() {
        let s = [(1000, 0, 5000), (20_000, 5000, 5000)];
        assert_eq!([500, 1500, 6500, 21_000, 30_000].map(|t| in_video(&s, t)), [Some(0), Some(500), Some(5000), Some(6000), None]);
    }
}
