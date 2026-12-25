//! One loop that everything is told to and that decides what happens.
use crate::{door::Knock, helper::Helper, store::{Item, Meeting, Recording, Store}, visca};
use serde_json::{json, Value};
use std::{collections::{BTreeMap, VecDeque}, path::{Path, PathBuf}, sync::mpsc, thread, time::{Duration, Instant, SystemTime, UNIX_EPOCH}};
use svale_core::{captions::{pause_mark, Segment}, director::{Director, Shot}, engine, media, meeting::{Asked, Command, Mode, State, Station as Rules, Who}, profile::{self, Problem, Profile}};

pub enum Msg { Door(Knock), Media(u32, Option<media::Event>), Engine(u32, Option<engine::Event>), Camera(String, Result<(), String>) }

const PLAIN_BANNER: &str = include_str!("lower_third.svg");
/// On air with nothing said for this long, the clerk is asked; and after the
/// second, the room goes to recess.
const QUIET_ASK: Duration = Duration::from_secs(10 * 60);
const QUIET_RECESS: Duration = Duration::from_secs(15 * 60);
/// Less room than this on the disk is said; about two hours of recording.
const LOW: u64 = 4 << 30;
/// Sound kept for an engine that may have to be started again: ten minutes.
const HELD: usize = 10 * 60 * 100;

struct Guest { say: mpsc::SyncSender<String>, who: Who, watches: bool }
struct Fall { at: Instant, wait: Duration }

pub struct Station {
    store: Store, profile_dir: PathBuf, profile: Option<Profile>, problems: Vec<Problem>, read_at: Option<SystemTime>, engine_cmd: Option<String>, tx: mpsc::Sender<Msg>,
    guests: BTreeMap<u64, Guest>, meeting: Option<Meeting>, rules: Rules, lines: Vec<Segment>, saying: String,
    media: Option<Helper>, media_no: u32, media_fall: Option<Fall>, encoder: String,
    engine: Option<Helper>, engine_no: u32, engine_fall: Option<Fall>, model: String,
    /// Sound given to the engine and not yet answered for, and the pieces it is to answer.
    held: VecDeque<engine::Do>, pieces: VecDeque<(u64, u64)>, answered_to: u64, spoke: Vec<(u64, String)>,
    director: Director, cameras: BTreeMap<String, bool>, mic: bool, visca_no: u32,
    trouble: BTreeMap<&'static str, String>, sound_at: Instant, quiet: bool, server_up: bool, behind: u64, dirty: bool, begun: Instant, quit: bool,
}

fn now_ms() -> u64 { SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64) }

/// Something that is another each time the computer starts.  Where it can't be
/// had it is empty, which counts as a new start: the careful answer.
fn boot() -> String {
    let out = |c: &str, a: &[&str]| std::process::Command::new(c).args(a).output().ok().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default();
    if cfg!(target_os = "linux") { std::fs::read_to_string("/proc/sys/kernel/random/boot_id").unwrap_or_default().trim().into() }
    else if cfg!(target_os = "macos") { out("sysctl", &["-n", "kern.bootsessionuuid"]) }
    else { out("powershell", &["-NoProfile", "-Command", "(Get-CimInstance Win32_OperatingSystem).LastBootUpTime.Ticks"]) }
}

fn beside(name: &str) -> PathBuf {
    std::env::current_exe().ok().and_then(|p| Some(p.parent()?.join(format!("{name}{}", std::env::consts::EXE_SUFFIX)))).unwrap_or_else(|| name.into())
}

impl Station {
    pub fn new(dir: PathBuf, profile: Option<PathBuf>, engine_cmd: Option<String>, tx: mpsc::Sender<Msg>) -> Station {
        let store = Store { dir: dir.clone() };
        let boot = boot();
        // A meeting that had not ended goes on.
        let mut meeting = store.all().pop().filter(|m| m.kept.want != State::Ended);
        let rules = meeting.as_ref().map_or_else(|| Rules::new(&boot), |m| Rules::resumed(&m.kept, &boot));
        if let Some(m) = &mut meeting { m.kept = rules.kept(); for r in &mut m.recordings { r.closed = true } let _ = store.save(m); }
        let lines = meeting.as_ref().map_or(Vec::new(), |m| store.lines(&m.id));
        let mut s = Station { profile_dir: profile.unwrap_or_else(|| dir.join("profile")), store, profile: None, problems: Vec::new(), read_at: None, engine_cmd, tx, guests: BTreeMap::new(), meeting, rules, lines, saying: String::new(),
            media: None, media_no: 0, media_fall: None, encoder: String::new(), engine: None, engine_no: 0, engine_fall: None, model: String::new(),
            held: VecDeque::new(), pieces: VecDeque::new(), answered_to: 0, spoke: Vec::new(), director: Director::default(), cameras: BTreeMap::new(), mic: false, visca_no: 0,
            trouble: BTreeMap::new(), sound_at: Instant::now(), quiet: false, server_up: false, behind: 0, dirty: true, begun: Instant::now(), quit: false };
        s.read_profile();
        s
    }

    pub fn run(mut self, rx: mpsc::Receiver<Msg>) {
        let mut ticked = Instant::now() - Duration::from_secs(1);
        while !self.quit {
            match rx.recv_timeout(Duration::from_millis(100)) {
                Ok(m) => self.hear(m),
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(_) => break,
            }
            if ticked.elapsed() >= Duration::from_millis(100) { ticked = Instant::now(); self.tick() }
        }
        if let Some(m) = self.media.take() { m.end(Duration::from_secs(8)) }
        if let Some(e) = self.engine.take() { e.end(Duration::from_secs(20)) }
    }

    fn hear(&mut self, m: Msg) {
        match m {
            Msg::Door(Knock::Came(id, say)) => { let _ = say.try_send(json!({"state": self.state()}).to_string()); self.guests.insert(id, Guest { say, who: Who::Clerk, watches: false }); }
            Msg::Door(Knock::Left(id)) => { self.guests.remove(&id); }
            Msg::Door(Knock::Said(id, v)) => {
                let Some(who) = self.guests.get(&id).map(|g| g.who) else { return };
                let mut reply = match self.asked(id, who, &v) { Ok(Value::Null) => json!({"ok": true}), Ok(more) => json!({"ok": true, "result": more}), Err(e) => json!({"ok": false, "error": e}) };
                reply["id"] = v["id"].clone();
                if let Some(g) = self.guests.get(&id) { let _ = g.say.try_send(reply.to_string()); }
                self.dirty = true;
            }
            Msg::Media(no, e) if no == self.media_no => match e { Some(e) => self.media_said(e), None => self.media_ended() },
            Msg::Engine(no, e) if no == self.engine_no => match e { Some(e) => self.engine_said(e), None => self.engine_ended() },
            Msg::Camera(id, r) => { match r { Ok(()) => { self.trouble.remove("camera"); } Err(e) => { self.trouble.insert("camera", format!("Camera {id}: {e}")); } } self.dirty = true }
            _ => {}
        }
    }

    // ---- what is asked ----

    fn asked(&mut self, id: u64, who: Who, v: &Value) -> Result<Value, String> {
        let text = |k: &str| v[k].as_str().map(str::trim).unwrap_or_default().to_string();
        match v["cmd"].as_str().unwrap_or_default() {
            "hello" => { if let (Some(g), "assistant") = (self.guests.get_mut(&id), v["who"].as_str().unwrap_or_default()) { g.who = Who::Outside } }
            "watch" => if let Some(g) = self.guests.get_mut(&id) { g.watches = v["on"].as_bool().unwrap_or(true) },
            "new" => {
                if self.meeting.as_ref().is_some_and(|m| m.kept.want != State::Ended) { return Err("A meeting is already under way. End it first.".into()) }
                if self.profile.is_none() { return Err("The profile has to be put right first.".into()) }
                let title = text("title");
                if title.is_empty() { return Err("Give the meeting a name.".into()) }
                self.new_meeting(title, agenda(&v["agenda"]))?;
            }
            "agenda" => {
                let new = agenda(&v["agenda"]);
                let m = self.meeting.as_mut().ok_or("There is no meeting yet.")?;
                // An item that keeps its name keeps its time.
                m.agenda = new.into_iter().map(|mut i| { i.at_ms = i.at_ms.or(m.agenda.iter().find(|o| o.title == i.title).and_then(|o| o.at_ms)); i }).collect();
                self.save()?;
            }
            "stamp" => {
                let at = self.time();
                let m = self.meeting.as_mut().ok_or("There is no meeting yet.")?;
                let i = v["item"].as_u64().ok_or("Say which item.")? as usize;
                m.agenda.get_mut(i).ok_or("There is no such item.")?.at_ms = if v["clear"] == true { None } else { Some(at) };
                self.save()?;
            }
            "go" => {
                let to: State = serde_json::from_value(v["to"].clone()).map_err(|_| "Say where to: active, recess, closed or ended.")?;
                if self.meeting.is_none() { return Err("There is no meeting yet.".into()) }
                return self.go(who, to);
            }
            "decline" => self.rules.decline(),
            "still_here" => self.sound_now(),
            "speaker" => { let mic = text("mic"); self.speaker(if mic.is_empty() { None } else { Some(mic) }) }
            "mic" => { let (mic, open) = (text("mic"), v["open"].as_bool().unwrap_or(false)); self.microphone(&mic, open) }
            "state" => return Ok(self.state()),
            "check" => return Ok(self.check()),
            "quit" => {
                if who != Who::Clerk || self.rules.want() == State::Active { return Err("Svale can't be shut down while the room is on air.".into()) }
                self.quit = true;
            }
            c => return Err(format!("There is no command \"{c}\".")),
        }
        Ok(Value::Null)
    }

    fn new_meeting(&mut self, title: String, agenda: Vec<Item>) -> Result<(), String> {
        self.rules = Rules::new(&boot());
        let began = now_ms();
        let m = Meeting { id: format!("{began}"), title, began, kept: self.rules.kept(), agenda, recordings: Vec::new() };
        self.store.save(&m)?;
        (self.meeting, self.director) = (Some(m), Director::default());
        self.lines.clear(); self.spoke.clear(); self.forget_sound(); self.answered_to = 0;
        // The helper is told which meeting it records when it starts.
        self.media_no += 1;
        if let Some(old) = self.media.take() { old.end(Duration::from_secs(6)) }
        self.media_fall = None;
        self.start_media();
        Ok(())
    }

    fn go(&mut self, who: Who, to: State) -> Result<Value, String> {
        let before = self.rules.clone();
        match self.rules.ask(who, to).map_err(|e| e.to_string())? {
            Asked::Offered => Ok(json!({"offered": true})),
            told => {
                // On disk before anybody acts on it.  Going off air goes ahead even when the disk refuses.
                if let Err(e) = self.keep() { if to == State::Active { self.rules = before; let _ = self.keep(); return Err(e) } self.trouble.insert("disk", e); }
                if let Asked::Tell(c) = told { self.tell_mode(c) }
                Ok(Value::Null)
            }
        }
    }
    fn tell_mode(&mut self, c: Command) {
        if c.mode != Mode::Live { self.saying.clear(); self.engine_do(engine::Do::Break) } else { self.sound_now() }
        if !self.media.as_ref().is_some_and(|m| m.tell(&media::Do::Mode { n: c.n, mode: c.mode })) { self.media = None; }
    }
    fn keep(&mut self) -> Result<(), String> { if let Some(m) = &mut self.meeting { m.kept = self.rules.kept() } self.save() }
    fn save(&mut self) -> Result<(), String> { self.meeting.as_ref().map_or(Ok(()), |m| self.store.save(m)) }
    /// The meeting's own time.
    fn time(&self) -> u64 { self.meeting.as_ref().map_or(0, |m| now_ms().saturating_sub(m.began)) }

    // ---- picture and sound ----

    fn start_media(&mut self) {
        let (Some(p), Some(m)) = (&self.profile, &self.meeting) else { return };
        if m.kept.want == State::Ended { return }
        let file = |f: &Option<PathBuf>| f.as_ref().map(|f| self.profile_dir.join(f));
        let setup = media::Setup { cameras: p.cameras.iter().map(|c| media::Source { id: c.id.clone(), source: c.source.clone() }).collect(), sound: p.sound.clone(),
            recordings: self.store.folder(&m.id), meeting: "opptak".into(), logo: p.logo.as_ref().map(|l| media::Logo { file: self.profile_dir.join(&l.file), x: l.x, y: l.y, opacity: l.opacity }),
            recess: file(&p.slates.recess), closed: file(&p.slates.closed_session), server: None, kbit: 3000, base_ms: self.time() };
        self.media_no += 1;
        let (no, tx) = (self.media_no, self.tx.clone());
        match Helper::start(&beside("svale-media"), &[], move |e| { let _ = tx.send(Msg::Media(no, e)); }) {
            Ok(h) => { h.tell(&media::Do::Open(Box::new(setup))); self.media = Some(h); }
            Err(e) => { self.trouble.insert("media", e); self.media_ended() }
        }
        self.cameras.clear();
        self.dirty = true;
    }
    fn media_ended(&mut self) {
        self.media = None;
        self.rules.media_fell();
        self.server_up = false;
        if let Some(m) = &mut self.meeting { for r in &mut m.recordings { r.closed = true } }
        let _ = self.save();
        self.media_fall = Some(next(self.media_fall.take()));
        self.dirty = true;
    }

    fn media_said(&mut self, e: media::Event) {
        use media::Event::*;
        match e {
            Ready { encoder } => {
                self.encoder = encoder;
                self.trouble.remove("media");
                let c = self.rules.media_back();
                self.tell_mode(c);
                self.show();
            }
            Done { n } => {
                self.rules.done(n);
                // An ended meeting needs neither helper.
                if self.rules.shown() == Some(State::Ended) { self.media_no += 1; if let Some(m) = self.media.take() { m.end(Duration::from_secs(6)) } }
            }
            FileBegun { path, at_ms } => { if let (Some(m), Some(f)) = (&mut self.meeting, name(&path)) { m.recordings.push(Recording { file: f, at_ms, closed: false, sent: false, cleared: false }) } let _ = self.save(); }
            FileClosed { path, .. } => {
                let f = name(&path);
                if let Some(m) = &mut self.meeting { for r in &mut m.recordings { if Some(&r.file) == f.as_ref() { r.closed = true } } }
                let _ = self.save();
            }
            Sound { at_ms, pcm } => { self.engine_do(engine::Do::Sound { at_ms, pcm }); return }
            Preview { jpeg } => { self.watchers(&json!({"preview": jpeg})); return }
            Level { input, speech } => { if speech > -50.0 { self.sound_now() } self.watchers(&json!({"level": {"input": input, "speech": speech}})); return }
            Server { up } => self.server_up = up,
            Camera { id, up } => { self.cameras.insert(id, up); }
            Microphone { up } => self.mic = up,
            Trouble { what } => { self.trouble.insert("media", what); }
        }
        if self.mic && self.cameras.values().all(|u| *u) && self.media.is_some() { self.trouble.remove("media"); }
        self.dirty = true;
    }

    // ---- words ----

    fn start_engine(&mut self) {
        let models = self.store.dir.join("models").display().to_string();
        let pause = self.profile.as_ref().map_or(2000, |p| p.rules.natural_pause_timeout_ms).to_string();
        let (program, args) = match &self.engine_cmd {
            Some(c) => { let mut w = c.split_whitespace().map(String::from); (PathBuf::from(w.next().unwrap_or_default()), w.collect()) }
            None => (beside("svale-engine"), vec!["--models".into(), models, "--pause-ms".into(), pause]),
        };
        self.engine_no += 1;
        let (no, tx) = (self.engine_no, self.tx.clone());
        match Helper::start(&program, &args, move |e| { let _ = tx.send(Msg::Engine(no, e)); }) {
            Ok(h) => {
                // What the last one had not answered is given to this one.
                for d in &self.held { h.tell(d); }
                self.pieces.clear();
                self.engine = Some(h);
            }
            Err(e) => { self.trouble.insert("engine", e); self.engine_ended() }
        }
    }
    fn engine_ended(&mut self) { self.engine = None; self.model.clear(); self.saying.clear(); self.engine_fall = Some(next(self.engine_fall.take())); self.dirty = true }
    fn engine_do(&mut self, d: engine::Do) {
        if matches!(d, engine::Do::Break) && self.held.is_empty() { return }
        if let Some(e) = &self.engine { if !e.tell(&d) { self.trouble.insert("engine", "The transcript can't keep up.".into()); } }
        self.held.push_back(d);
        while self.held.len() > HELD { self.held.pop_front(); }
    }
    fn forget_sound(&mut self) { self.held.clear(); self.pieces.clear() }

    fn engine_said(&mut self, e: engine::Event) {
        use engine::Event::{Behind, Done, Heard, Nothing, Ready, Saying, Trouble};
        match e {
            Ready { model } => { self.model = model; self.trouble.remove("engine"); }
            Heard { id, end_ms, .. } => { self.pieces.push_back((id, end_ms)); return }
            Saying { text, .. } => if self.rules.want() == State::Active { self.saying = text },
            engine::Event::Segment { id, start_ms, end_ms, text } => {
                // Heard once already, by an engine that ended before it could be let go.
                if start_ms >= self.answered_to.saturating_sub(200) || self.answered_to == 0 {
                    let speaker = self.who_spoke(start_ms, end_ms);
                    self.add(Segment { start_ms, end_ms, speaker, text });
                }
                self.answered(id);
            }
            Nothing { id } => self.answered(id),
            Behind { ms } => self.behind = ms,
            Trouble { what } => { self.trouble.insert("engine", what); }
            Done => {}
        }
        self.dirty = true;
    }
    fn add(&mut self, s: Segment) {
        let Some(id) = self.meeting.as_ref().map(|m| m.id.clone()) else { return };
        let most = self.profile.as_ref().map_or(10_000, |p| p.rules.long_pause_marker_threshold_ms);
        let mark = self.lines.last().and_then(|l| Some(Segment { start_ms: l.end_ms, end_ms: s.start_ms, speaker: String::new(), text: pause_mark(l.end_ms, s.start_ms, most)? }));
        for l in mark.into_iter().chain([s]) {
            if let Err(e) = self.store.add_line(&id, &l) { self.trouble.insert("disk", format!("The transcript can't be saved: {e}.")); }
            self.lines.push(l);
        }
        self.saying.clear();
    }
    fn answered(&mut self, id: u64) {
        while let Some((i, end)) = self.pieces.front().copied() {
            if i > id { break }
            self.pieces.pop_front();
            self.answered_to = end;
        }
        if self.pieces.is_empty() { self.behind = 0 }
        // A little before the end is kept, for a turn that begins there.
        let to = self.answered_to.saturating_sub(1000);
        while matches!(self.held.front(), Some(engine::Do::Sound { at_ms, .. }) if *at_ms < to) || matches!((self.held.front(), self.held.get(1)), (Some(engine::Do::Break), _)) { self.held.pop_front(); }
    }
    /// Whose microphone was open for most of the time.
    fn who_spoke(&self, start: u64, end: u64) -> String {
        let mut best: BTreeMap<&str, u64> = BTreeMap::new();
        for (i, (from, mic)) in self.spoke.iter().enumerate() {
            let to = self.spoke.get(i + 1).map_or(u64::MAX, |n| n.0);
            let both = to.min(end).saturating_sub((*from).max(start));
            if both > 0 && !mic.is_empty() { *best.entry(mic).or_default() += both }
        }
        best.into_iter().max_by_key(|b| b.1).and_then(|(m, _)| self.profile.as_ref()?.seat(m)).map_or(String::new(), |s| s.speaker_name.clone())
    }

    // ---- who speaks, and what is shown ----

    fn speaker(&mut self, mic: Option<String>) {
        // Chosen by hand: whoever was open is closed.
        while let Some(open) = self.director.speaking().map(String::from) { self.microphone(&open, false) }
        if let Some(m) = mic { self.microphone(&m, true) }
    }
    fn microphone(&mut self, mic: &str, open: bool) {
        let Some(p) = &self.profile else { return };
        let was = self.director.speaking().map(String::from);
        let shot = self.director.mic(p, mic, open, self.begun.elapsed().as_millis() as u64);
        let now = self.director.speaking().map(String::from);
        if was != now { self.spoke.push((self.time(), now.unwrap_or_default())); self.show() }
        if let Some(s) = shot { self.shoot(s) }
        self.dirty = true;
    }
    /// The banner and the gain of whoever speaks.
    fn show(&mut self) {
        let (Some(p), Some(m)) = (&self.profile, &self.media) else { return };
        let seat = self.director.speaking().and_then(|m| p.seat(m));
        let svg = seat.map_or(String::new(), |s| {
            let own = p.lower_third.as_ref().and_then(|f| std::fs::read_to_string(self.profile_dir.join(f)).ok());
            profile::lower_third(own.as_deref().unwrap_or(PLAIN_BANNER), &s.speaker_name, &s.title_or_party)
        });
        m.tell(&media::Do::Banner { svg });
        m.tell(&media::Do::Gain { db: seat.map_or(0.0, |s| s.gain_offset_db) });
    }
    fn shoot(&mut self, s: Shot) {
        let (Shot::Seat { camera, preset, .. } | Shot::Wide { camera, preset }) = s;
        // In recess and in a closed session the cameras stand still.
        if self.rules.want() != State::Active { return }
        let address = self.profile.as_ref().and_then(|p| p.cameras.iter().find(|c| c.id == camera)?.control.clone());
        if let (Some(a), Some(preset)) = (address, preset) {
            self.visca_no += 1;
            let (tx, n, id) = (self.tx.clone(), self.visca_no, camera.clone());
            thread::spawn(move || { let r = visca::go(&a, preset, n); let _ = tx.send(Msg::Camera(id, r)); });
        }
        if let Some(m) = &self.media { m.tell(&media::Do::Camera { id: camera }); }
    }

    // ---- time passing ----

    fn sound_now(&mut self) { self.sound_at = Instant::now(); if self.quiet { self.quiet = false; self.dirty = true } }

    fn tick(&mut self) {
        let due = |f: &Option<Fall>| f.as_ref().is_none_or(|f| f.at.elapsed() >= f.wait);
        let under_way = self.meeting.as_ref().is_some_and(|m| m.kept.want != State::Ended);
        if self.media.is_none() && under_way && due(&self.media_fall) { self.start_media() }
        if self.engine.is_none() && under_way && due(&self.engine_fall) { self.start_engine() }

        if self.rules.want() == State::Active {
            if let Some(s) = self.profile.as_ref().and_then(|p| self.director.tick(p, self.begun.elapsed().as_millis() as u64)) { self.shoot(s) }
            let still = self.sound_at.elapsed();
            if still > QUIET_ASK && !self.quiet { self.quiet = true; self.dirty = true }
            if still > QUIET_RECESS { let _ = self.go(Who::Outside, State::Recess); self.sound_now(); self.trouble.insert("quiet", "Nothing was said for 15 minutes, so the room went to recess.".into()); }
        }
        if (self.begun.elapsed().as_millis() / 100).is_multiple_of(20) {
            self.read_profile();
            match fs4::available_space(&self.store.dir) {
                Ok(b) if b < LOW => { self.trouble.insert("space", format!("The disk is nearly full: {} GB left. Make room before the next meeting.", b >> 30)); }
                Ok(_) => { self.trouble.remove("space"); }
                Err(_) => {}
            }
        }
        if self.dirty { self.dirty = false; let s = json!({"state": self.state()}).to_string(); self.guests.retain(|_, g| !matches!(g.say.try_send(s.clone()), Err(mpsc::TrySendError::Disconnected(_)))); }
    }

    /// The profile is read again when a file in its folder has changed.
    fn read_profile(&mut self) {
        let newest = std::fs::read_dir(&self.profile_dir).into_iter().flatten().flatten().filter_map(|e| e.metadata().ok()?.modified().ok()).max();
        if self.read_at.is_some() && newest == self.read_at { return }
        self.read_at = newest;
        match Profile::read(&self.profile_dir) {
            Ok(p) => {
                self.problems.clear();
                if self.profile.as_ref() == Some(&p) { return }
                let again = self.profile.as_ref().is_some_and(|o| o.cameras != p.cameras || o.sound != p.sound || o.logo != p.logo || o.slates != p.slates);
                self.profile = Some(p);
                self.show();
                // New cameras or pictures need the helper started again: not while the room is on air.
                if again && self.rules.want() != State::Active { self.media_no += 1; if let Some(m) = self.media.take() { m.end(Duration::from_secs(6)) } self.media_ended(); self.media_fall = None }
                else if again { self.trouble.insert("profile", "New cameras and pictures are used after the next recess.".into()); }
            }
            // The one in use stays.
            Err(p) => self.problems = p,
        }
        self.dirty = true;
    }

    // ---- telling ----

    fn watchers(&self, v: &Value) { let s = v.to_string(); for g in self.guests.values().filter(|g| g.watches) { let _ = g.say.try_send(s.clone()); } }

    fn state(&self) -> Value {
        let m = self.meeting.as_ref();
        json!({
            "meeting": m.map(|m| json!({"id": m.id, "title": m.title, "began": m.began, "time_ms": self.time(), "state": self.rules.shown(), "wanted": self.rules.want(), "offered": self.rules.offered(), "agenda": m.agenda,
                "files": m.recordings.len(), "to_send": m.recordings.iter().filter(|r| r.closed && !r.sent).count()})),
            "quiet": self.quiet,
            "municipality": self.profile.as_ref().map(|p| &p.name), "problems": self.problems, "profile_folder": self.profile_dir,
            "seats": self.profile.as_ref().map(|p| p.seats.iter().map(|s| json!({"mic": s.mic_id, "name": s.speaker_name, "title": s.title_or_party})).collect::<Vec<_>>()),
            "speaking": self.director.speaking(), "cameras": self.cameras, "microphone": self.mic, "encoder": self.encoder, "model": self.model, "behind_ms": self.behind,
            "server": {"up": self.server_up}, "trouble": self.trouble.values().collect::<Vec<_>>(),
            "lines": self.lines[self.lines.len().saturating_sub(200)..], "line_count": self.lines.len(), "saying": self.saying,
        })
    }

    /// Whether this computer is ready for a meeting: each thing, and what to do about it.
    fn check(&self) -> Value {
        let mut all = Vec::new();
        let mut say = |what: &str, ok: bool, fix: String| all.push(json!({"what": what, "ok": ok, "fix": if ok { String::new() } else { fix }}));
        say("profile", self.profile.is_some() && self.problems.is_empty(), if self.problems.is_empty() { format!("Write {}.", self.profile_dir.join(profile::FILE).display()) } else { self.problems.iter().map(|p| format!("{}: {}", p.at, p.fix)).collect::<Vec<_>>().join("\n") });
        say("cameras", self.profile.as_ref().is_some_and(|p| !p.cameras.is_empty()), "Add a [[camera]] with an id and a source to the profile.".into());
        for n in ["svale-media", "svale-engine"] { say(n, beside(n).is_file(), format!("{} is missing. Install Svale again.", beside(n).display())) }
        let lacks = std::process::Command::new(beside("svale-media")).arg("--check").output().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default();
        say("picture and sound", lacks.is_empty(), format!("Install what is missing: {lacks}"));
        let models = self.store.dir.join("models");
        say("speech model", self.engine_cmd.is_some() || models.join("silero_vad.onnx").is_file(), format!("Fetch the Norwegian speech model into {}.", models.display()));
        let left = fs4::available_space(&self.store.dir).unwrap_or(0);
        say("disk", left >= LOW, format!("{} GB left. Make room: a meeting takes about 1.5 GB an hour.", left >> 30));
        json!({"ready": all.iter().all(|c| c["ok"] == true), "checks": all})
    }
}

fn agenda(v: &Value) -> Vec<Item> {
    v.as_array().into_iter().flatten().filter_map(|i| i.as_str().map(|t| Item { title: t.trim().into(), at_ms: None }).or_else(|| serde_json::from_value(i.clone()).ok())).filter(|i| !i.title.is_empty()).collect()
}
fn name(p: &Path) -> Option<String> { p.file_name()?.to_str().map(String::from) }
/// At once the first time, then waiting longer; one that has run well for a minute begins anew.
fn next(last: Option<Fall>) -> Fall {
    let wait = match last { Some(f) if f.at.elapsed() < f.wait + Duration::from_secs(60) => (f.wait * 2).clamp(Duration::from_secs(1), Duration::from_secs(30)), _ => Duration::ZERO };
    Fall { at: Instant::now(), wait }
}
