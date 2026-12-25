//! Many viewers of one meeting, each as a player does it: wait for the next
//! part in the playlist, fetch it, and ask for the words every other second.
//!
//!   crowd HOST:PORT MEETING VIEWERS SECONDS
use std::{sync::{atomic::{AtomicU64, Ordering::Relaxed}, Arc, Mutex}, time::{Duration, Instant}};
use tokio::{io::{AsyncReadExt, AsyncWriteExt, BufReader, AsyncBufReadExt}, net::TcpStream};

struct Viewer { s: BufReader<TcpStream>, host: String, no: usize }
impl Viewer {
    async fn get(&mut self, path: &str) -> std::io::Result<(u16, Vec<u8>)> {
        self.s.get_mut().write_all(format!("GET {path} HTTP/1.1\r\nHost: {}\r\nX-Forwarded-For: v{}\r\n\r\n", self.host, self.no).as_bytes()).await?;
        let (mut code, mut size, mut line) = (0, 0, String::new());
        loop {
            line.clear();
            if self.s.read_line(&mut line).await? == 0 { return Err(std::io::Error::other("closed")) }
            let l = line.trim().to_ascii_lowercase();
            if l.is_empty() { break }
            if let Some(c) = l.strip_prefix("http/1.1 ") { code = c[..3].parse().unwrap_or(0) }
            if let Some(n) = l.strip_prefix("content-length: ") { size = n.parse().unwrap_or(0) }
        }
        let mut body = vec![0; size];
        self.s.read_exact(&mut body).await?;
        Ok((code, body))
    }
}

/// The newest part: its segment, its number and its address.
fn newest(list: &str) -> Option<(u64, usize, String)> {
    let uri = list.lines().rev().find(|l| l.starts_with("#EXT-X-PART:"))?.split("URI=\"").nth(1)?.split('"').next()?;
    let (n, p) = uri.rsplit_once("/s")?.1.strip_suffix(".mp4")?.split_once('.')?;
    Some((n.parse().ok()?, p.parse().ok()?, uri.into()))
}

#[tokio::main]
async fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let (host, id, viewers, seconds) = (a[0].clone(), a[1].clone(), a[2].parse::<usize>().unwrap(), a[3].parse::<u64>().unwrap());
    let _ = rlimit::increase_nofile_limit(1 << 20);
    let (parts, bytes, bad, stalled) = (Arc::new(AtomicU64::new(0)), Arc::new(AtomicU64::new(0)), Arc::new(AtomicU64::new(0)), Arc::new(AtomicU64::new(0)));
    let gaps = Arc::new(Mutex::new(Vec::<u32>::new()));
    let begun = Instant::now();
    let all: Vec<_> = (0..viewers).map(|no| {
        let (host, id, parts, bytes, bad, stalled, gaps) = (host.clone(), id.clone(), parts.clone(), bytes.clone(), bad.clone(), stalled.clone(), gaps.clone());
        tokio::spawn(async move {
            // They come over five seconds, as people do when a meeting begins.
            tokio::time::sleep(Duration::from_millis((no * 5000 / viewers) as u64)).await;
            let watch = async {
                let mut v = Viewer { s: BufReader::new(TcpStream::connect(&host).await?), host: host.clone(), no };
                let base = format!("/live/{id}/");
                let (_, l) = v.get(&format!("{base}index.m3u8")).await?;
                let Some(mut at) = newest(&String::from_utf8_lossy(&l)) else { return Err(std::io::Error::other("no parts")) };
                let (mut last, mut words, mut mine) = (Instant::now(), Instant::now(), Vec::new());
                while begun.elapsed().as_secs() < seconds {
                    let (code, l) = v.get(&format!("{base}index.m3u8?_HLS_msn={}&_HLS_part={}", at.0, at.1 + 1)).await?;
                    if code != 200 { bad.fetch_add(1, Relaxed); continue }
                    let Some(next) = newest(&String::from_utf8_lossy(&l)) else { continue };
                    if next == at { bad.fetch_add(1, Relaxed); continue }
                    at = next;
                    let (code, b) = v.get(&format!("{base}{}", at.2)).await?;
                    if code != 200 || b.is_empty() { bad.fetch_add(1, Relaxed); }
                    let gap = last.elapsed().as_millis() as u32;
                    // The player holds 2.4 seconds: longer than that and the picture stops.
                    if gap > 2400 { stalled.fetch_add(1, Relaxed); }
                    (last, _, _) = (Instant::now(), parts.fetch_add(1, Relaxed), bytes.fetch_add(b.len() as u64, Relaxed));
                    mine.push(gap);
                    if words.elapsed() > Duration::from_secs(2) { words = Instant::now(); if v.get(&format!("{base}now.json")).await?.0 != 200 { bad.fetch_add(1, Relaxed); } }
                }
                gaps.lock().unwrap().extend(mine);
                Ok::<(), std::io::Error>(())
            };
            if watch.await.is_err() { bad.fetch_add(1, Relaxed); }
        })
    }).collect();
    for t in all { let _ = t.await; }
    let mut g = gaps.lock().unwrap().clone();
    g.sort_unstable();
    let at = |p: f64| g.get(((g.len().max(1) - 1) as f64 * p) as usize).copied().unwrap_or(0);
    println!("{viewers} viewers, {} parts, {} Mbit/s; between parts: half {} ms, 99% {} ms, longest {} ms; stalled {}, bad {}", parts.load(Relaxed), bytes.load(Relaxed) * 8 / 1_000_000 / seconds, at(0.5), at(0.99), at(1.0), stalled.load(Relaxed), bad.load(Relaxed));
}
