//! The window's end of the station's socket.  The station is started when it
//! is not running, and goes on without the window.
use gtk::glib;
use serde_json::{json, Value};
use std::{cell::{Cell, RefCell}, collections::HashMap, io::{BufRead, BufReader, Write}, os::unix::{net::UnixStream, process::CommandExt}, path::{Path, PathBuf}, process::{Command, Stdio}, rc::Rc, thread, time::Duration};

pub enum News { Connected(UnixStream), Said(Value), Lost(String) }
type Then = Box<dyn FnOnce(Result<Value, String>)>;

pub struct Station { out: RefCell<Option<UnixStream>>, n: Cell<u64>, waiting: RefCell<HashMap<u64, Then>> }

fn start(dir: &Path) -> Result<(), String> {
    let program = std::env::current_exe().map_err(|e| e.to_string())?.with_file_name("svale-service");
    let mut c = Command::new(&program);
    c.arg("--data").arg(dir).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    if let Ok(e) = std::env::var("SVALE_ENGINE") { c.arg("--engine").arg(e); }
    // Not of the window's group: closing the window's terminal does not end the meeting.
    c.process_group(0).spawn().map(|mut child| { thread::spawn(move || child.wait()); }).map_err(|e| format!("{}: {e}", program.display()))
}

fn listen(dir: PathBuf, tell: async_channel::Sender<News>) {
    let mut tries = 0u32;
    loop {
        match UnixStream::connect(dir.join("station.sock")) {
            Ok(s) => {
                tries = 0;
                let Ok(mut write) = s.try_clone() else { return };
                let _ = write.write_all(b"{\"cmd\":\"watch\"}\n{\"id\":0,\"cmd\":\"state\"}\n");
                if tell.send_blocking(News::Connected(write)).is_err() { return }
                for l in BufReader::new(s).lines().map_while(Result::ok) {
                    if let Ok(v) = serde_json::from_str(&l) { if tell.send_blocking(News::Said(v)).is_err() { return } }
                }
                if tell.send_blocking(News::Lost(String::new())).is_err() { return }
            }
            Err(_) => {
                // Asked to start at once, and again if nothing has come of it.
                if tries.is_multiple_of(50) { if let Err(e) = start(&dir) { let _ = tell.send_blocking(News::Lost(e)); } }
                tries += 1;
            }
        }
        thread::sleep(Duration::from_millis(100));
    }
}

impl Station {
    /// `heard` gets every state, preview and level; None when the station is away.
    pub fn open(dir: PathBuf, heard: impl Fn(Result<Value, String>) + 'static) -> Rc<Station> {
        let (tx, rx) = async_channel::bounded(64);
        thread::spawn(move || listen(dir, tx));
        let me = Rc::new(Station { out: RefCell::new(None), n: Cell::new(0), waiting: RefCell::default() });
        let my = me.clone();
        glib::spawn_future_local(async move {
            while let Ok(news) = rx.recv().await {
                match news {
                    News::Connected(s) => { my.out.replace(Some(s)); }
                    News::Lost(why) => {
                        my.out.replace(None);
                        for (_, then) in my.waiting.take() { then(Err(svale_core::words::t("Trying again."))) }
                        heard(Err(why));
                    }
                    News::Said(v) => match v["id"].as_u64() {
                        Some(0) => heard(Ok(json!({"state": v["result"]}))),
                        Some(id) => {
                            let then = my.waiting.borrow_mut().remove(&id);
                            if let Some(f) = then { f(if v["ok"] == true { Ok(v["result"].clone()) } else { Err(svale_core::words::t(v["error"].as_str().unwrap_or_default())) }) }
                        }
                        None => heard(Ok(v)),
                    },
                }
            }
        });
        me
    }

    pub fn ask(&self, mut what: Value, then: impl FnOnce(Result<Value, String>) + 'static) {
        let id = self.n.get() + 1;
        self.n.set(id);
        what["id"] = id.into();
        let sent = self.out.borrow_mut().as_mut().is_some_and(|s| s.write_all(format!("{what}\n").as_bytes()).is_ok());
        if sent { self.waiting.borrow_mut().insert(id, Box::new(then)); } else { then(Err(svale_core::words::t("Trying again."))) }
    }
}
