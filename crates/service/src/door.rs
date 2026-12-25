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
