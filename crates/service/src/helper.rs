//! A helper process: started, listened to line by line, and seen to end.
use serde::{de::DeserializeOwned, Serialize};
use std::{io::{BufRead, BufReader, Write}, path::Path, process::{Child, ChildStdin, Command, Stdio}, sync::mpsc, thread, time::{Duration, Instant}};

pub struct Helper { child: Child, input: Option<mpsc::SyncSender<String>> }

impl Helper {
    /// `said` is given each line it says, and nothing when it has ended.
    pub fn start<E: DeserializeOwned>(program: &Path, args: &[String], said: impl Fn(Option<E>) + Send + 'static) -> Result<Helper, String> {
        let mut child = Command::new(program).args(args).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn()
            .map_err(|e| format!("{} can't be started: {e}.", program.display()))?;
        let (Some(input), Some(out)) = (child.stdin.take(), child.stdout.take()) else { return Err("It has no input or output.".into()) };
        thread::spawn(move || {
            for line in BufReader::new(out).lines().map_while(Result::ok) { if let Ok(e) = serde_json::from_str(&line) { said(Some(e)) } }
            said(None);
        });
        // Written from a thread of its own, so that a helper that stands still never holds up the station.
        let (tx, rx) = mpsc::sync_channel::<String>(4096);
        thread::spawn(move || write(input, rx));
        Ok(Helper { child, input: Some(tx) })
    }

    /// Whether it could be told.
    pub fn tell(&self, what: &impl Serialize) -> bool {
        let Ok(line) = serde_json::to_string(what) else { return false };
        self.input.as_ref().is_some_and(|i| i.try_send(line).is_ok())
    }

    /// Close its input, which tells it to finish, and give it time to.
    pub fn end(mut self, within: Duration) {
        self.input = None;
        let until = Instant::now() + within;
        while Instant::now() < until { if !matches!(self.child.try_wait(), Ok(None)) { return } thread::sleep(Duration::from_millis(20)) }
    }
}
impl Drop for Helper { fn drop(&mut self) { let _ = self.child.kill(); let _ = self.child.wait(); } }

fn write(mut input: ChildStdin, lines: mpsc::Receiver<String>) {
    for l in lines { if input.write_all(l.as_bytes()).and_then(|_| input.write_all(b"\n")).and_then(|_| input.flush()).is_err() { return } }
}
