//! Where a window finds the station: a socket only the same user can open.
//! Nothing listens on the network.
use interprocess::local_socket::{prelude::*, GenericFilePath, GenericNamespaced, ListenerOptions, Name, Stream};
use serde_json::Value;
use std::{io::{BufRead, BufReader, Write}, path::{Path, PathBuf}, sync::{atomic::{AtomicU64, Ordering}, mpsc, Arc}, thread, time::Duration};

pub fn socket(dir: &Path) -> PathBuf { dir.join("station.sock") }

fn name(dir: &Path) -> std::io::Result<Name<'static>> {
    if cfg!(windows) {
        let tag: String = dir.display().to_string().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
        return format!("svale-{tag}").to_ns_name::<GenericNamespaced>();
    }
    socket(dir).to_fs_name::<GenericFilePath>()
}

pub enum Knock { Came(u64, mpsc::SyncSender<String>), Said(u64, Value), Left(u64) }

/// One end of the line to a station: reading and writing go on at the same time.
pub struct Line(Arc<Stream>);
impl std::io::Read for Line { fn read(&mut self, b: &mut [u8]) -> std::io::Result<usize> { (&*self.0).read(b) } }
impl Write for Line { fn write(&mut self, b: &[u8]) -> std::io::Result<usize> { (&*self.0).write(b) } fn flush(&mut self) -> std::io::Result<()> { (&*self.0).flush() } }
/// The line to the station of this folder, as one to read from and one to write to.
#[allow(dead_code)] // Used by the assistant's program, not by the station.
pub fn connect(dir: &Path) -> std::io::Result<(Line, Line)> { let s = Arc::new(Stream::connect(name(dir)?)?); Ok((Line(s.clone()), Line(s))) }

/// Whether another station already answers here.
pub fn taken(dir: &Path) -> bool { name(dir).and_then(Stream::connect).is_ok() }

pub fn open(dir: &Path, tell: impl Fn(Knock) + Send + Clone + 'static) -> std::io::Result<()> {
    if cfg!(unix) { let _ = std::fs::remove_file(socket(dir)); }
    let listener = ListenerOptions::new().name(name(dir)?).create_sync()?;
    #[cfg(unix)]
    { use std::os::unix::fs::PermissionsExt; std::fs::set_permissions(socket(dir), std::fs::Permissions::from_mode(0o600))?; }
    thread::spawn(move || {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        for conn in listener.incoming() {
            let Ok(conn) = conn else { thread::sleep(Duration::from_millis(100)); continue };
            let (id, tell) = (NEXT.fetch_add(1, Ordering::Relaxed), tell.clone());
            let conn = Arc::new(conn);
            let (read, write) = (conn.clone(), conn);
            let (tx, rx) = mpsc::sync_channel::<String>(256);
            thread::spawn(move || for l in rx { let mut w = &*write; if w.write_all(l.as_bytes()).and_then(|_| w.write_all(b"\n")).is_err() { return } });
            thread::spawn(move || {
                tell(Knock::Came(id, tx));
                for l in BufReader::new(&*read).lines().map_while(Result::ok) { if let Ok(v) = serde_json::from_str(&l) { tell(Knock::Said(id, v)) } }
                tell(Knock::Left(id));
            });
        }
    });
    Ok(())
}
