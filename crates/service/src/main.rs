//! The station: runs the meeting and its helpers, whether or not a window is
//! open.  A window, or an assistant's helper, finds it on a local socket and
//! speaks one JSON object per line:
//!
//!   -> {"id":1,"cmd":"go","to":"active"}
//!   <- {"id":1,"ok":true}   or   {"id":1,"ok":false,"error":"..."}
//!   <- {"state":{...}}      whenever something has changed
//!   <- {"preview":"..."}, {"level":{...}}   to those that said {"cmd":"watch"}
//!
//! One that begins with {"cmd":"hello","who":"assistant"} can never put the
//! room on air.
//!
//!   svale-service [--data DIR] [--profile DIR] [--engine "PROGRAM ARGS"]
mod door;
mod helper;
mod station;
mod store;
mod uplink;
mod visca;

use std::{path::PathBuf, sync::mpsc};

fn data() -> PathBuf {
    let var = |k: &str| std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from);
    if cfg!(windows) { var("LOCALAPPDATA").unwrap_or_default().join("Svale") }
    else if cfg!(target_os = "macos") { var("HOME").unwrap_or_default().join("Library/Application Support/Svale") }
    else { var("XDG_DATA_HOME").unwrap_or_else(|| var("HOME").unwrap_or_default().join(".local/share")).join("svale") }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let arg = |n: &str| args.iter().position(|a| a == n).and_then(|i| args.get(i + 1)).cloned();
    let dir = arg("--data").map_or_else(data, PathBuf::from);
    // Said outright: with more than one to choose from, the library gives up when it first connects.
    // This one, though marked as old, needs no C compiler of its own, and what is sent here is public in the end.
    #[expect(deprecated)]
    let _ = rustls::crypto::ring::default_provider().install_default();
    let run = || -> Result<(), String> {
        std::fs::create_dir_all(&dir).map_err(|e| format!("{} can't be made: {e}.", dir.display()))?;
        if door::taken(&dir) { return Err("Svale is already running for this user.".into()) }
        let (tx, rx) = mpsc::channel();
        let t = tx.clone();
        door::open(&dir, move |k| { let _ = t.send(station::Msg::Door(k)); }).map_err(|e| format!("The window's door can't be opened: {e}."))?;
        station::Station::new(dir.clone(), arg("--profile").map(PathBuf::from), arg("--engine"), tx).run(rx);
        Ok(())
    };
    if let Err(e) = run() { eprintln!("svale-service: {e}"); std::process::exit(1) }
}
