//! The chamber's side of the connection to the server.  It is always the
//! chamber that connects, so nothing has to be opened in the building.
use crate::{station::Msg, store::write_whole};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{fs::File, io::{ErrorKind, Read, Seek, SeekFrom}, net::{TcpStream, ToSocketAddrs}, path::{Path, PathBuf}, sync::{atomic::{AtomicBool, Ordering}, mpsc, Arc}, thread, time::{Duration, Instant}};
use svale_core::link::{FromChamber, FromServer};
use tungstenite::{client::IntoClientRequest, stream::MaybeTlsStream, Error, Message};

/// Which server, and the key this chamber shows it.  Kept apart from the
/// profile, which may be passed around.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct Address { pub url: String, pub key: String }

impl Address {
    pub fn new(url: &str, key: &str) -> Result<Address, String> {
        let url = url.trim().trim_end_matches('/');
        let uri: tungstenite::http::Uri = url.parse().map_err(|_| "That is not an address. It looks like https://moter.kommune.no.")?;
        let host = uri.host().ok_or("That is not an address. It looks like https://moter.kommune.no.")?;
        match uri.scheme_str() {
            Some("https") => {}
            // The key would be readable on its way.
            Some("http") if ["127.0.0.1", "localhost"].contains(&host) => {}
            _ => return Err("The address has to begin with https://.".into()),
        }
        if uri.path() != "/" || uri.query().is_some() { return Err("Give only the server's name, with nothing after it.".into()) }
        if key.trim().is_empty() { return Err("The chamber key is missing. It was shown when the municipality was added on the server.".into()) }
        Ok(Address { url: url.into(), key: key.trim().into() })
    }
    pub fn host(&self) -> String { self.url.parse::<tungstenite::http::Uri>().ok().and_then(|u| u.host().map(String::from)).unwrap_or_default() }

    fn file(dir: &Path) -> PathBuf { dir.join("server.json") }
    pub fn read(dir: &Path) -> Option<Address> { serde_json::from_slice(&std::fs::read(Address::file(dir)).ok()?).ok() }
    pub fn keep(&self, dir: &Path) -> std::io::Result<()> {
        let file = Address::file(dir);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            // Made beforehand, so that the key is never in a file others can read.
            let beside = file.with_extension("new");
            let _ = std::fs::remove_file(&beside);
            std::fs::OpenOptions::new().create_new(true).write(true).mode(0o600).open(&beside)?;
        }
        write_whole(&file, &serde_json::to_vec(self)?)
    }
}

pub enum Heard { Up, Down(String), Said(FromServer) }

/// Ends its connection when it is dropped.
pub struct Uplink { tx: mpsc::Sender<FromChamber>, stop: Arc<AtomicBool> }
impl Drop for Uplink { fn drop(&mut self) { self.stop.store(true, Ordering::Relaxed); } }

impl Uplink {
    pub fn start(to: Address, no: u32, tell: mpsc::Sender<Msg>) -> Uplink {
        let (tx, rx) = mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        let ended = stop.clone();
        thread::spawn(move || {
            let mut wait = Duration::from_secs(1);
            while !ended.load(Ordering::Relaxed) {
                let begun = Instant::now();
                let why = talk(&to, &rx, &ended, |h| { let _ = tell.send(Msg::Server(no, h)); }).err().unwrap_or_default();
                if tell.send(Msg::Server(no, Heard::Down(why))).is_err() { return }
                // Longer and longer, up to half a minute, and anew after a connection that held.
                wait = if begun.elapsed() > Duration::from_secs(60) { Duration::from_secs(1) } else { (wait * 2).min(Duration::from_secs(30)) };
                let until = Instant::now() + wait / 2;
                while Instant::now() < until && !ended.load(Ordering::Relaxed) { thread::sleep(Duration::from_millis(100)) }
            }
        });
        Uplink { tx, stop }
    }
    pub fn say(&self, m: FromChamber) { let _ = self.tx.send(m); }
}

fn talk(to: &Address, rx: &mpsc::Receiver<FromChamber>, stop: &AtomicBool, tell: impl Fn(Heard)) -> Result<(), String> {
    let mut request = format!("ws{}/v1/agent/connect", to.url.strip_prefix("http").unwrap_or_default()).into_client_request().map_err(|e| e.to_string())?;
    let key = format!("Bearer {}", to.key).parse().map_err(|_| "The chamber key has signs in it that can't be sent.")?;
    request.headers_mut().insert("Authorization", key);
    let (host, tls) = (to.host(), to.url.starts_with("https"));
    let port = request.uri().port_u16().unwrap_or(if tls { 443 } else { 80 });
    let addresses = (host.trim_matches(['[', ']']), port).to_socket_addrs().map_err(|e| format!("{host} can't be found: {e}."))?;
    let mut tcp = Err(format!("{host} has no address."));
    for a in addresses {
        tcp = TcpStream::connect_timeout(&a, Duration::from_secs(8)).map_err(|e| format!("{host} can't be reached: {e}."));
        if tcp.is_ok() { break }
    }
    let tcp = tcp?;
    tcp.set_read_timeout(Some(Duration::from_secs(10))).and_then(|_| tcp.set_write_timeout(Some(Duration::from_secs(10)))).map_err(|e| e.to_string())?;
    let (mut ws, _) = tungstenite::client_tls(request, tcp).map_err(|e| match e {
        tungstenite::HandshakeError::Failure(Error::Http(r)) if r.status() == 401 => "The server does not know this chamber key.".to_string(),
        tungstenite::HandshakeError::Failure(Error::Http(r)) => format!("The server answered {}.", r.status()),
        e => format!("{host}: {e}."),
    })?;
    match ws.get_ref() { MaybeTlsStream::Plain(s) => s.set_read_timeout(Some(Duration::from_millis(50))), MaybeTlsStream::Rustls(s) => s.sock.set_read_timeout(Some(Duration::from_millis(50))), _ => Ok(()) }.map_err(|e| e.to_string())?;
    // What was meant for an earlier connection is said anew by the station.
    while rx.try_recv().is_ok() {}
    tell(Heard::Up);
    let mut heard = Instant::now();
    loop {
        if stop.load(Ordering::Relaxed) { let _ = ws.close(None); let _ = ws.flush(); return Ok(()) }
        for m in rx.try_iter() { ws.send(Message::text(serde_json::to_string(&m).unwrap_or_default())).map_err(|e| e.to_string())?; }
        match ws.read() {
            Ok(Message::Text(t)) => { heard = Instant::now(); if let Ok(m) = serde_json::from_str(&t) { tell(Heard::Said(m)) } }
            Ok(Message::Close(_)) => return Err("The server closed the connection.".into()),
            Ok(_) => heard = Instant::now(),
            Err(Error::Io(e)) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {}
            Err(e) => return Err(format!("The connection to the server was lost: {e}.")),
        }
        // The server is heard every ten seconds.
        if heard.elapsed() > Duration::from_secs(35) { return Err("The server is silent.".into()) }
    }
}

const PIECE: usize = 8 << 20;

/// Send a finished recording, from where an earlier try left off.  Only when
/// the server has all of it, and has checked it, does this say it went well.
pub fn upload(to: &Address, meeting: &str, path: &Path) -> Result<(), String> {
    let name = path.file_name().and_then(|n| n.to_str()).ok_or("The recording has no name.")?;
    let url = format!("{}/v1/agent/files/{meeting}/{name}", to.url);
    let key = format!("Bearer {}", to.key);
    let agent: ureq::Agent = ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(600))).timeout_connect(Some(Duration::from_secs(10))).max_redirects(0).build().into();
    let cant = |e: std::io::Error| format!("{} can't be read: {e}.", path.display());
    let mut f = File::open(path).map_err(cant)?;
    let size = f.metadata().map_err(cant)?.len();
    let mut sum = Sha256::new();
    let mut buf = vec![0; 1 << 20];
    loop { let n = f.read(&mut buf).map_err(cant)?; if n == 0 { break } sum.update(&buf[..n]) }
    let sha: String = sum.finalize().iter().map(|b| format!("{b:02x}")).collect();
    let read = |r: Result<ureq::http::Response<ureq::Body>, ureq::Error>| -> Result<Value, String> {
        r.map_err(|e| format!("The recording can't be sent: {e}."))?.body_mut().read_json().map_err(|e| format!("The server's answer can't be read: {e}."))
    };
    let mut at = read(agent.get(&url).header("Authorization", &key).call())?;
    let mut last = None;
    while at["whole"] != true {
        let from = at["have"].as_u64().unwrap_or(0).min(size);
        if last == Some(from) && from < size { return Err("The server does not take the recording.".into()) }
        last = Some(from);
        f.seek(SeekFrom::Start(from)).map_err(cant)?;
        let mut piece = Vec::with_capacity(PIECE);
        Read::by_ref(&mut f).take(PIECE as u64).read_to_end(&mut piece).map_err(cant)?;
        at = read(agent.put(&format!("{url}?from={from}&size={size}&sha={sha}")).header("Authorization", &key).send(&piece[..]))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_key_is_only_sent_where_nobody_can_read_it() {
        for ok in ["https://moter.no", "https://moter.no/", "http://127.0.0.1:8080", "http://localhost:1"] { assert!(Address::new(ok, "k").is_ok(), "{ok}") }
        for bad in ["http://moter.no", "moter.no", "", "https://moter.no/x", "ftp://moter.no", "http://localhost.evil.no"] { assert!(Address::new(bad, "k").is_err(), "{bad}") }
        assert!(Address::new("https://moter.no", " ").is_err());
    }
}
