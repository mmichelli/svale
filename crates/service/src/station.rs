//! One loop that everything is told to and that decides what happens.
use crate::{door::Knock, helper::Helper, store::{write_whole, Item, Meeting, Recording, Store}, uplink::{self, Address, Heard, Uplink}, visca};
use serde_json::{json, Value};
use std::{collections::{BTreeMap, VecDeque}, path::{Path, PathBuf}, sync::mpsc, thread, time::{Duration, Instant, SystemTime, UNIX_EPOCH}};
use svale_core::{captions::{pause_mark, Segment}, colour::{hex, rgb}, director::{Director, Shot}, engine, hearing::{self, Words}, link::{FromChamber, FromServer, Plan}, media, meeting::{Asked, Command, Mode, State, Station as Rules, Who}, profile::{self, Problem, Profile}};

pub enum Msg { Door(Knock), Media(u32, Option<media::Event>), Engine(u32, Option<engine::Event>), Camera(String, Result<(), String>), Server(u32, Heard), Sent(String, String, Result<(), String>) }

const PLAIN_BANNER: &str = include_str!("lower_third.svg");
/// On air with nothing said for this long, the clerk is asked; and after the
/// second, the room goes to recess.
const QUIET_ASK: Duration = Duration::from_secs(10 * 60);
const QUIET_RECESS: Duration = Duration::from_secs(15 * 60);
/// Less room than this on the disk is said; about two hours of recording.
const LOW: u64 = 4 << 30;
/// Sound kept for an engine that may have to be started again: ten minutes.
const HELD: usize = 10 * 60 * 100;
/// How many lines the server is sent at a time.
const LINES: usize = 200;
/// Before the name of a speaker who has no seat, where a microphone would stand.
const GUEST: &str = "name:";
/// Louder than this is sound from the room, and not only the noise of an open line, in dBFS.
const SOUND: f64 = -55.0;
/// A planned meeting can still be chosen this long after it should have begun.
const LATE_MS: u64 = 6 * 3600 * 1000;
/// How long after it was last heard the sound still counts as working.
const HEARD: Duration = Duration::from_secs(60);
/// A recording the server has is kept here this long as well, if there is room.
const KEEP_MS: u64 = 30 * 24 * 3600 * 1000;

struct Guest { say: mpsc::SyncSender<String>, who: Who, watches: bool }
struct Fall { at: Instant, wait: Duration }

/// The server, as the chamber sees it.
#[derive(Default)]
struct Relay {
    to: Option<Address>, link: Option<Uplink>, no: u32, up: bool, why: String, viewers: usize,
    /// Where the picture goes, and for which meeting.
    stream: Option<(String, media::Server)>,
    /// How many lines the server has of each meeting it has answered for.
    has: BTreeMap<String, usize>,
    /// What it was last told of the meeting, and of the words being said.
    told: Option<svale_core::link::Meeting>, said: String,
    /// A recording is on its way; and when the last try failed.
    sending: bool, failed: Option<Fall>,
    /// What the server has made of the last meeting.
    after: Option<svale_core::link::After>,
}

pub struct Station {
    store: Store, profile_dir: PathBuf, profile: Option<Profile>, problems: Vec<Problem>, read_at: Option<SystemTime>, engine_cmd: Option<String>, tx: mpsc::Sender<Msg>,
    guests: BTreeMap<u64, Guest>, meeting: Option<Meeting>, rules: Rules, lines: Vec<Segment>, saying: String,
    media: Option<Helper>, media_no: u32, media_fall: Option<Fall>, encoder: String,
    engine: Option<Helper>, engine_no: u32, engine_fall: Option<Fall>, model: String,
    /// Sound given to the engine and not yet answered for, and the pieces it is to answer.
    held: VecDeque<engine::Do>, pieces: VecDeque<(u64, u64)>, answered_to: u64, spoke: Vec<(u64, String)>,
    director: Director, cameras: BTreeMap<String, bool>, mic: bool, visca_no: u32,
    trouble: BTreeMap<&'static str, String>, sound_at: Instant, loud_at: Option<Instant>, sounds: bool, quiet: bool, server_up: bool, relay: Relay, older: Vec<Meeting>, plans: Vec<Plan>, colour: Option<String>, behind: u64, dirty: bool, begun: Instant, quit: bool,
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
        let plans = store.plans();
        let colour = store.colour();
        let boot = boot();
        // A meeting that had not ended goes on.
        let mut all = store.all();
        let mut meeting = all.pop_if(|m| !m.ended());
        // One that was left standing is not taken up again, but what was recorded is still sent.
        for m in all.iter_mut().filter(|m| !m.ended()) { m.kept.want = State::Ended; for r in &mut m.recordings { r.closed = true } let _ = store.save(m); }
        let older = all.into_iter().filter(|m| !m.delivered || m.recordings.iter().any(|r| !r.cleared)).collect();
        let rules = meeting.as_ref().map_or_else(|| Rules::new(&boot), |m| Rules::resumed(&m.kept, &boot));
        if let Some(m) = &mut meeting { if m.kept.want != rules.want() { m.since = Some(now_ms()) } m.kept = rules.kept(); for r in &mut m.recordings { r.closed = true } let _ = store.save(m); }
        let lines = meeting.as_ref().map_or(Vec::new(), |m| store.lines(&m.id));
        let mut s = Station { profile_dir: profile.unwrap_or_else(|| dir.join("profile")), store, profile: None, problems: Vec::new(), read_at: None, engine_cmd, tx, guests: BTreeMap::new(), meeting, rules, lines, saying: String::new(),
            media: None, media_no: 0, media_fall: None, encoder: String::new(), engine: None, engine_no: 0, engine_fall: None, model: String::new(),
            held: VecDeque::new(), pieces: VecDeque::new(), answered_to: 0, spoke: Vec::new(), director: Director::default(), cameras: BTreeMap::new(), mic: false, visca_no: 0,
            trouble: BTreeMap::new(), sound_at: Instant::now(), loud_at: None, sounds: false, quiet: false, server_up: false, relay: Relay::default(), older, plans, colour, behind: 0, dirty: true, begun: Instant::now(), quit: false };
        s.read_profile();
        if let Some(to) = Address::read(&dir) { s.connect(to) }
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
            Msg::Server(no, h) if no == self.relay.no => { self.server_said(h); self.dirty = true }
            Msg::Sent(id, file, r) => self.recording_sent(&id, &file, r),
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
                if self.meeting.as_ref().is_some_and(|m| !m.ended()) { return Err("A meeting is already under way. End it first.".into()) }
                if self.profile.is_none() { return Err("The profile has to be put right first.".into()) }
                let plan = match v["plan"].as_i64() { None => None, Some(id) => Some(self.plans.iter().find(|p| p.id == id).ok_or("That meeting is not in the timetable any more.")?.clone()) };
                // What is not said is as it was planned.
                let title = Some(text("title")).filter(|t| !t.is_empty()).or_else(|| Some(plan.as_ref()?.title.clone())).ok_or("Give the meeting a name.")?;
                let planned = |k: &str, of: fn(&Plan) -> &Vec<String>| if let (true, Some(p)) = (v[k].is_null(), &plan) { json!(of(p)) } else { v[k].clone() };
                let words = words(&planned("words", |p| &p.words))?;
                self.new_meeting(title, agenda(&planned("agenda", |p| &p.agenda)), words, v["practice"] == true, plan.map(|p| (p.id, p.at)))?;
            }
            "agenda" => {
                if self.rules.want() == State::Closed && who == Who::Outside { return Err("Only the person in the room can do this during a closed session.".into()) }
                // From then on it is the organisation's, on the server.
                if self.rules.want() == State::Ended { return Err("The meeting has ended. Its agenda can be put right on the server.".into()) }
                let new = agenda(&v["agenda"]);
                let m = self.meeting.as_mut().ok_or("There is no meeting yet.")?;
                (m.agenda, m.item) = svale_core::agenda::replace(&m.agenda, m.item, new);
                self.save()?;
            }
            "words" => {
                let new = words(&v["words"])?;
                let closed = self.rules.want() == State::Closed && who == Who::Outside;
                if closed { return Err("Only the person in the room can do this during a closed session.".into()) }
                self.meeting.as_mut().ok_or("There is no meeting yet.")?.words = new;
                self.save()?;
            }
            "item" => {
                let to = svale_core::agenda::To::read(&v["to"])?;
                let (state, at) = (self.rules.want(), self.time());
                let m = self.meeting.as_mut().ok_or("There is no meeting yet.")?;
                if state == State::Ended { return Err("The meeting has ended.".into()) }
                if state == State::Closed && who == Who::Outside { return Err("Only the person in the room can do this during a closed session.".into()) }
                // Two that press at the same moment move it once.
                if let Some(from) = v.get("from") { if from.as_u64() != m.item.map(|n| n as u64) { return Err(m.item.map_or("The meeting is not on any item now.".into(), |n| format!("The meeting is on item {n} now."))) } }
                svale_core::agenda::go(&mut m.agenda, &mut m.item, to, (state == State::Active).then_some(at))?;
                let now = m.item;
                self.save()?;
                return Ok(json!({"item": now}));
            }
            "stamp" => {
                let at = self.time();
                let m = self.meeting.as_mut().ok_or("There is no meeting yet.")?;
                let i = v["item"].as_u64().filter(|n| *n > 0).ok_or("Say which item, counted from 1.")? as usize - 1;
                m.agenda.get_mut(i).ok_or("There is no such item.")?.at_ms = if v["clear"] == true { None } else { Some(at) };
                self.save()?;
            }
            "go" => {
                let to: State = serde_json::from_value(v["to"].clone()).map_err(|_| "Say where to: active, recess, closed or ended.")?;
                if self.meeting.is_none() { return Err("There is no meeting yet.".into()) }
                return self.go(who, to);
            }
            // Only a person can say that the room is still in use, or answer what the clerk was asked.
            "decline" | "still_here" if who != Who::Clerk => return Err("Only the person in the room can do this.".into()),
            "decline" => self.rules.decline(),
            "preset" => {
                let (camera, preset) = (text("camera"), v["preset"].as_u64().and_then(|p| u8::try_from(p).ok()).ok_or("Say which preset, by its number.")?);
                if !self.profile.as_ref().is_some_and(|p| p.cameras.iter().any(|c| c.id == camera)) { return Err(format!("There is no camera \"{camera}\".")) }
                if self.rules.want() != State::Active { return Err("The cameras stand still while the room is off air.".into()) }
                self.shoot(Shot::Wide { camera, preset: Some(preset) });
            }
            "server" => {
                if who != Who::Clerk { return Err("Only somebody at this computer can choose the server.".into()) }
                let to = Address::new(&text("url"), &text("key"))?;
                to.keep(&self.store.dir).map_err(|e| format!("The server's address can't be saved: {e}."))?;
                // Another organisation has another timetable.
                if self.relay.to.as_ref().is_some_and(|old| *old != to) { self.plans.clear(); let _ = self.store.keep_plans(&[]); self.colour = None; let _ = self.store.keep_colour(&None); }
                self.connect(to);
            }
            "profile" => {
                // One that can't be read is shown as it last was.
                let text = std::fs::read_to_string(self.profile_dir.join(profile::FILE)).unwrap_or_default();
                let p = toml::from_str::<Profile>(&text).ok().or_else(|| self.profile.clone());
                return Ok(json!({"profile": p, "version": version(&text), "problems": self.problems}));
            }
            "save_profile" => {
                if who != Who::Clerk && self.meeting.as_ref().is_some_and(|m| !m.ended()) { return Err("Only the person in the room can change the setup during a meeting.".into()) }
                let p: Profile = serde_json::from_value(v["profile"].clone()).map_err(|e| format!("The setup can't be read: {e}."))?;
                let file = self.profile_dir.join(profile::FILE);
                let old = std::fs::read(&file).unwrap_or_default();
                if v["version"].as_str().is_some_and(|s| s != version(&String::from_utf8_lossy(&old))) { return Err("Somebody else has changed the setup. Open it again.".into()) }
                let wrong = p.wrong(&self.profile_dir);
                if !wrong.is_empty() { return Ok(json!({"saved": false, "problems": wrong})) }
                // The one before is kept, with whatever a person had written in it.
                let kept = std::fs::create_dir_all(&self.profile_dir).and_then(|()| if old.is_empty() { Ok(()) } else { write_whole(&self.profile_dir.join("profile.before.toml"), &old) });
                kept.and_then(|()| write_whole(&file, p.text().as_bytes())).map_err(|e| format!("The setup can't be saved: {e}."))?;
                self.read_at = None;
                self.read_profile();
                return Ok(json!({"saved": true}));
            }
            "still_here" => self.sound_now(),
            "speaker" => {
                let name = text("name").split_whitespace().collect::<Vec<_>>().join(" ");
                if name.chars().count() > 80 { return Err("That name is too long.".into()) }
                let mic = if name.is_empty() { text("mic") } else { format!("{GUEST}{name}") };
                self.speaker(if mic.is_empty() { None } else { Some(mic) })
            }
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

    fn new_meeting(&mut self, title: String, agenda: Vec<Item>, words: Vec<String>, practice: bool, plan: Option<(i64, u64)>) -> Result<(), String> {
        self.rules = Rules::new(&boot());
        let began = now_ms();
        let m = Meeting { id: format!("{began}"), title, began, kept: self.rules.kept(), agenda, item: None, words, since: Some(began), plan: plan.map(|p| p.0), at: plan.map(|p| p.1), practice, recordings: Vec::new(), delivered: false };
        self.store.save(&m)?;
        self.older.extend(self.meeting.replace(m));
        self.director = Director::default();
        self.lines.clear(); self.spoke.clear(); self.forget_sound(); self.answered_to = 0;
        (self.loud_at, self.sounds) = (None, false);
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
                let at = self.time();
                if to == State::Active { self.trouble.remove("quiet"); }
                if let Some(m) = &mut self.meeting { m.since = Some(now_ms()) }
                if let (State::Active, Some(m)) = (to, &mut self.meeting) { svale_core::agenda::begin(&mut m.agenda, m.item, Some(at)) }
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
        self.show();
    }
    fn keep(&mut self) -> Result<(), String> { if let Some(m) = &mut self.meeting { m.kept = self.rules.kept() } self.save() }
    fn save(&mut self) -> Result<(), String> { self.meeting.as_ref().map_or(Ok(()), |m| self.store.save(m)) }
    /// The meeting's own time.
    fn time(&self) -> u64 { self.meeting.as_ref().map_or(0, |m| now_ms().saturating_sub(m.began)) }

    // ---- picture and sound ----

    fn start_media(&mut self) {
        let (Some(p), Some(m)) = (&self.profile, &self.meeting) else { return };
        if m.ended() { return }
        let file = |f: &Option<PathBuf>| f.as_ref().map(|f| self.profile_dir.join(f));
        let setup = media::Setup { cameras: p.cameras.iter().map(|c| media::Source { id: c.id.clone(), source: c.source.clone() }).collect(), sound: p.sound.clone(),
            recordings: self.store.folder(&m.id), meeting: "opptak".into(), logo: p.logo.as_ref().map(|l| media::Logo { file: self.profile_dir.join(&l.file), x: l.x, y: l.y, opacity: l.opacity }),
            recess: file(&p.slates.recess), closed: file(&p.slates.closed_session), server: self.relay.stream.as_ref().filter(|(id, _)| *id == m.id).map(|(_, s)| s.clone()), kbit: 3000, base_ms: self.time(), colour: self.colour.clone() };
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
            }
            Done { n } => {
                self.rules.done(n);
                if self.rules.shown() == Some(State::Idle) { if let Some(m) = &self.media { m.tell(&media::Do::Look { on: true }); } }
                if self.rules.shown() == Some(State::Ended) { if let Some(m) = self.meeting.take_if(|m| m.practice) { let _ = std::fs::remove_dir_all(self.store.folder(&m.id)); self.lines.clear(); self.forget_sound(); } }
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
            Level { input, speech } => { if speech > -50.0 { self.sound_now() }
                if input > SOUND { self.loud_at = Some(Instant::now()) }
                self.watchers(&json!({"level": {"input": input, "speech": speech}})); return }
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
            Saying { text, .. } => if self.rules.want() == State::Active { self.saying = self.hearing().correct(&text) },
            engine::Event::Segment { id, start_ms, end_ms, text } => {
                // Heard once already, by an engine that ended before it could be let go.
                if start_ms >= self.answered_to.saturating_sub(200) || self.answered_to == 0 {
                    let speaker = self.who_spoke(start_ms, end_ms);
                    let text = self.hearing().correct(&text);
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
    /// The meeting's own words first, then the room's, then the names of those who sit there.
    fn hearing(&self) -> Words {
        let (room, seats) = self.profile.as_ref().map_or((&[][..], &[][..]), |p| (&p.words[..], &p.seats[..]));
        let own = self.meeting.as_ref().map_or(&[][..], |m| &m.words[..]);
        Words::new(own.iter().chain(room).map(String::as_str).chain(seats.iter().flat_map(|s| std::iter::once(s.speaker_name.as_str()).chain(s.speaker_name.split_whitespace()))))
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
        best.into_iter().max_by_key(|b| b.1).and_then(|(m, _)| self.name_of(m)).map_or(String::new(), |n| n.0)
    }

    /// The name and title of whoever a microphone belongs to, or of somebody without a seat.
    fn name_of(&self, mic: &str) -> Option<(String, String)> {
        if let Some(name) = mic.strip_prefix(GUEST) { return Some((name.into(), String::new())) }
        self.profile.as_ref()?.seat(mic).map(|s| (s.speaker_name.clone(), s.title_or_party.clone()))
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
        // Nobody's name stands over the recess picture.
        let named = self.director.speaking().and_then(|m| self.name_of(m));
        let svg = named.filter(|_| self.rules.want() == State::Active).map_or(String::new(), |(name, title)| {
            let own = p.lower_third.as_ref().and_then(|f| std::fs::read_to_string(self.profile_dir.join(f)).ok());
            let plain = self.colour.as_ref().map_or(PLAIN_BANNER.into(), |c| PLAIN_BANNER.replace("#1F4DA1", c).replace("#E1EBF4", "#FFFFFF"));
            profile::lower_third(own.as_deref().unwrap_or(&plain), &name, &title)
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

    // ---- the server ----

    fn connect(&mut self, to: Address) {
        let no = self.relay.no + 1;
        self.relay = Relay { link: Some(Uplink::start(to.clone(), no, self.tx.clone())), to: Some(to), no, sending: self.relay.sending, ..Relay::default() };
        self.stream_to(None);
    }
    fn say(&self, m: FromChamber) { if let (Some(l), true) = (&self.relay.link, self.relay.up) { l.say(m) } }
    fn stream_to(&self, to: Option<media::Server>) { if let Some(m) = &self.media { m.tell(&media::Do::Server { to }); } }
    fn is_now(&self, id: &str) -> bool { self.meeting.as_ref().is_some_and(|m| m.id == id) }
    fn lines_of(&self, id: &str) -> Vec<Segment> { if self.is_now(id) { self.lines.clone() } else { self.store.lines(id) } }

    fn server_said(&mut self, h: Heard) {
        match h {
            Heard::Up => {
                (self.relay.up, self.relay.why, self.relay.told, self.relay.said) = (true, String::new(), None, String::new());
                self.relay.has.clear();
                for m in self.older.iter().filter(|m| !m.delivered) { self.say(FromChamber::Meeting(m.told(Some(State::Ended), self.store.lines(&m.id).len()))) }
            }
            Heard::Down(why) => (self.relay.up, self.relay.why, self.relay.viewers) = (false, why, 0),
            Heard::Said(FromServer::Have { meeting, lines, files }) => {
                let all = self.lines_of(&meeting);
                let known = self.meeting.iter_mut().chain(&mut self.older).find(|m| m.id == meeting);
                let Some(m) = known else { return };
                for r in m.recordings.iter_mut().filter(|r| files.contains(&r.file)) { r.sent = true }
                if lines < all.len() { self.send_lines(&meeting, &all, lines) }
                self.relay.has.insert(meeting, lines);
                self.see_delivered();
            }
            Heard::Said(FromServer::Stream { meeting, port, passphrase }) => {
                let Some(to) = &self.relay.to else { return };
                let to = media::Server { address: format!("{}:{port}", to.host()), stream_id: meeting.clone(), passphrase };
                let same = self.relay.stream.as_ref().is_some_and(|(id, s)| *id == meeting && *s == to);
                if !same && self.is_now(&meeting) { self.relay.stream = Some((meeting, to.clone())); self.stream_to(Some(to)) }
            }
            Heard::Said(FromServer::Viewers { count }) => self.relay.viewers = count,
            Heard::Said(FromServer::After(a)) => self.relay.after = Some(a),
            Heard::Said(FromServer::Colour { colour }) => {
                // It goes into a drawing, so only what is a colour does.
                self.colour = colour.and_then(|c| rgb(&c)).map(hex);
                if let Err(e) = self.store.keep_colour(&self.colour) { eprintln!("svale-service: the colour can't be kept: {e}") }
                self.show();
            }
            Heard::Said(FromServer::Plans { plans }) => {
                if let Err(e) = self.store.keep_plans(&plans) { eprintln!("svale-service: the timetable can't be kept: {e}") }
                self.plans = plans;
            }
            Heard::Said(FromServer::Ask { id, what }) => {
                // Only what an outside system has a use for.
                let r = match what["cmd"].as_str() { _ if self.meeting.as_ref().is_some_and(|m| m.practice) => Err("The room is practising.".into()), Some("go" | "agenda" | "item" | "preset") => self.asked(0, Who::Outside, &what), _ => Err("The room does not do that for others.".into()) };
                let offered = matches!(&r, Ok(v) if v["offered"] == true);
                let item = self.meeting.as_ref().and_then(|m| m.item);
                self.say(FromChamber::Answer { id, ok: r.is_ok(), error: r.err().unwrap_or_default(), offered, item });
            }
        }
    }

    /// The next of these lines, from number `from` on.
    fn send_lines(&self, meeting: &str, all: &[Segment], from: usize) {
        let lines = all[from..all.len().min(from + LINES)].to_vec();
        self.say(FromChamber::Lines { meeting: meeting.into(), from, lines });
    }

    /// Tell the server what has changed since it was last told.
    fn tell_server(&mut self) {
        if !self.relay.up { return }
        let Some(m) = self.meeting.as_ref().filter(|m| !m.practice) else { return };
        let (id, now) = (m.id.clone(), m.told(self.rules.shown(), 0));
        if self.relay.told.as_ref() != Some(&now) {
            self.relay.told = Some(now.clone());
            self.say(FromChamber::Meeting(svale_core::link::Meeting { lines: self.lines.len(), ..now }));
        }
        // It has answered for all it was sent, and there is more.
        let sent = self.relay.has.get(&id).copied();
        if let Some(from) = sent.filter(|n| *n < self.lines.len()) {
            self.relay.has.remove(&id);
            self.send_lines(&id, &self.lines, from);
        }
        if self.saying != self.relay.said {
            self.relay.said = self.saying.clone();
            let at = self.time();
            if self.rules.want() == State::Active && !self.saying.is_empty() { self.say(FromChamber::Saying { meeting: id, line: Segment { start_ms: at, end_ms: at, speaker: self.who_spoke(at.saturating_sub(5000), at), text: self.saying.clone() } }) }
        }
    }

    /// One finished recording at a time, and none while the room is on air: the line is the stream's.
    fn send_recording(&mut self) {
        let wait = self.relay.failed.as_ref().is_some_and(|f| f.at.elapsed() < f.wait.max(Duration::from_secs(5)));
        if !self.relay.up || self.relay.sending || wait || self.rules.want() == State::Active { return }
        let Some(to) = self.relay.to.clone() else { return };
        // The server has to know the meeting first.
        let next = self.meeting.iter().chain(&self.older).filter(|m| self.relay.has.contains_key(&m.id)).find_map(|m| Some((m.id.clone(), m.to_send().next()?.file.clone())));
        let Some((id, file)) = next else { return };
        self.relay.sending = true;
        let (tx, path) = (self.tx.clone(), self.store.folder(&id).join(&file));
        thread::spawn(move || { let r = uplink::upload(&to, &id, &path); let _ = tx.send(Msg::Sent(id, file, r)); });
    }
    fn recording_sent(&mut self, id: &str, file: &str, r: Result<(), String>) {
        self.relay.sending = false;
        match r {
            Ok(()) => {
                (self.relay.failed, _) = (None, self.trouble.remove("sending"));
                if let Some(m) = self.meeting.iter_mut().chain(&mut self.older).find(|m| m.id == id) {
                    for r in m.recordings.iter_mut().filter(|r| r.file == file) { r.sent = true }
                    let _ = self.store.save(m);
                }
                self.see_delivered();
            }
            Err(e) => { self.trouble.insert("sending", e); self.relay.failed = Some(next(self.relay.failed.take())) }
        }
        self.dirty = true;
    }
    fn see_delivered(&mut self) {
        for m in self.meeting.iter_mut().chain(&mut self.older).filter(|m| m.ended() && !m.delivered) {
            let Some(has) = self.relay.has.get(&m.id) else { continue };
            if m.recordings.iter().all(|r| r.sent) && *has >= self.store.lines(&m.id).len() { m.delivered = true; let _ = self.store.save(m); }
        }
    }

    /// Recordings go from here only when the server has them, oldest first:
    /// after a month, or sooner when the disk is nearly full.
    fn clear(&mut self, low: bool) {
        let now = now_ms();
        for m in self.older.iter_mut().filter(|m| m.delivered) {
            if !low && now.saturating_sub(m.began) < KEEP_MS { continue }
            let Some(r) = m.recordings.iter_mut().find(|r| r.sent && !r.cleared) else { continue };
            // Noted before it goes, so that the note never says less than is true.
            r.cleared = true;
            let path = self.store.folder(&m.id).join(&r.file);
            if self.store.save(m).is_ok() { let _ = std::fs::remove_file(path); }
            return;
        }
    }

    // ---- time passing ----

    fn sound_now(&mut self) { self.sound_at = Instant::now(); if self.quiet { self.quiet = false; self.dirty = true } }

    fn tick(&mut self) {
        let due = |f: &Option<Fall>| f.as_ref().is_none_or(|f| f.at.elapsed() >= f.wait);
        let under_way = self.meeting.as_ref().is_some_and(|m| !m.ended());
        if self.media.is_none() && under_way && due(&self.media_fall) { self.start_media() }
        if self.engine.is_none() && under_way && due(&self.engine_fall) { self.start_engine() }

        if self.rules.want() == State::Active {
            if let Some(s) = self.profile.as_ref().and_then(|p| self.director.tick(p, self.begun.elapsed().as_millis() as u64)) { self.shoot(s) }
            let still = self.sound_at.elapsed();
            if still > QUIET_ASK && !self.quiet { self.quiet = true; self.dirty = true }
            if still > QUIET_RECESS { let _ = self.go(Who::Outside, State::Recess); self.sound_now(); self.trouble.insert("quiet", "Nothing was said for 15 minutes, so the room went to recess.".into()); }
        }
        let sounds = self.loud_at.is_some_and(|t| t.elapsed() < HEARD);
        if sounds != self.sounds { self.sounds = sounds; self.dirty = true }
        if (self.begun.elapsed().as_millis() / 100).is_multiple_of(20) {
            self.read_profile();
            let left = fs4::available_space(&self.store.dir);
            self.clear(left.as_ref().is_ok_and(|b| *b < LOW));
            match left {
                Ok(b) if b < LOW => { self.trouble.insert("space", format!("The disk is nearly full: {} GB left. Make room before the next meeting.", b >> 30)); }
                Ok(_) => { self.trouble.remove("space"); }
                Err(_) => {}
            }
        }
        if self.dirty { self.tell_server() }
        self.send_recording();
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
            "meeting": m.map(|m| json!({"id": m.id, "title": m.title, "began": m.began, "time_ms": self.time(), "state": self.rules.shown(), "wanted": self.rules.want(), "offered": self.rules.offered(), "agenda": m.agenda, "item": m.item, "words": m.words, "practice": m.practice,
                "files": m.recordings.len(), "to_send": m.to_send().count(), "since": m.since, "delivered": m.delivered, "folder": self.store.folder(&m.id), "ready": self.ready(), "plan": m.plan, "at": m.at, "after": self.relay.after.as_ref().filter(|a| a.meeting == m.id)})),
            "to_send": self.meeting.iter().chain(&self.older).map(|m| m.to_send().count()).sum::<usize>(),
            "quiet": self.quiet, "plans": self.coming(), "colour": self.colour,
            "organisation": self.profile.as_ref().map(|p| &p.name), "problems": self.problems, "profile_folder": self.profile_dir,
            "seats": self.profile.as_ref().map(|p| p.seats.iter().map(|s| json!({"mic": s.mic_id, "name": s.speaker_name, "title": s.title_or_party})).collect::<Vec<_>>()),
            "speaking": self.director.speaking(), "cameras": self.cameras, "microphone": self.mic, "encoder": self.encoder, "model": self.model, "behind_ms": self.behind,
            "server": {"url": self.relay.to.as_ref().map(|t| &t.url), "connected": self.relay.up, "why": self.relay.why, "up": self.server_up, "watching": self.relay.viewers}, "trouble": self.trouble.values().collect::<Vec<_>>(),
            "lines": self.lines[self.lines.len().saturating_sub(200)..], "line_count": self.lines.len(), "saying": self.saying,
        })
    }

    /// The planned meetings that can be chosen now.  The server may be away, so what has been held here is left out here too.
    fn coming(&self) -> Vec<&Plan> {
        if self.meeting.as_ref().is_some_and(|m| !m.ended()) { return Vec::new() }
        let held = |p: &Plan| self.meeting.iter().chain(&self.older).any(|m| m.plan == Some(p.id) && !m.recordings.is_empty());
        self.plans.iter().filter(|p| p.at + LATE_MS > now_ms() && !held(p)).collect()
    }

    /// Before a meeting begins: whether its picture, sound, captions and server really work.
    fn ready(&self) -> Vec<Value> {
        let Some(p) = self.profile.as_ref().filter(|_| self.rules.want() == State::Idle) else { return Vec::new() };
        let row = |what: String, ok: bool, fix: String| json!({"what": what, "ok": ok, "fix": if ok { String::new() } else { fix }});
        let mut all: Vec<Value> = p.cameras.iter().map(|c| row(if p.cameras.len() == 1 { "Picture".into() } else { format!("Picture from {}", c.id) }, self.cameras.get(&c.id) == Some(&true), "No picture yet. See that the camera is on and connected.".into())).collect();
        all.push(row("Sound from the room".into(), self.sounds, "Nothing is heard yet. Say something in a microphone, or check the mixer.".into()));
        all.push(row("Captions".into(), !self.model.is_empty(), "The captions are not ready yet. The meeting can begin without them.".into()));
        all.push(self.server_row());
        all
    }
    /// To have no server is a choice, and not a fault.
    fn server_row(&self) -> Value {
        let (chosen, up) = (self.relay.to.is_some(), self.relay.up);
        let note = if chosen { "" } else { "No server is chosen. The meeting is recorded here, and nothing is sent." };
        let fix = if !chosen || up { "" } else { "The server does not answer, so the public sees nothing. The meeting is recorded here, and Svale keeps trying." };
        json!({"what": "Server", "ok": !chosen || up, "note": note, "fix": fix, "why": self.relay.why})
    }

    /// Whether this computer is ready for a meeting: each thing, and what to do about it.
    fn check(&self) -> Value {
        let mut all = Vec::new();
        let mut say = |what: &str, ok: bool, fix: String| all.push(json!({"what": what, "ok": ok, "fix": if ok { String::new() } else { fix }}));
        say("profile", self.profile.is_some() && self.problems.is_empty(), if self.problems.is_empty() { format!("Write {}.", self.profile_dir.join(profile::FILE).display()) } else { self.problems.iter().map(|p| if p.at.is_empty() { p.fix.clone() } else { format!("{}: {}", p.at, p.fix) }).collect::<Vec<_>>().join("\n") });
        // Without a profile that has been said already.
        for n in ["svale-media", "svale-engine"] { say(n, beside(n).is_file(), format!("{} is missing. Install Svale again.", beside(n).display())) }
        let lacks = std::process::Command::new(beside("svale-media")).arg("--check").output().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default();
        say("picture and sound", lacks.is_empty(), format!("Install what is missing: {lacks}"));
        let models = self.store.dir.join("models");
        say("speech model", self.engine_cmd.is_some() || models.join("silero_vad.onnx").is_file(), format!("Fetch the Norwegian speech model into {}.", models.display()));
        let left = fs4::available_space(&self.store.dir).unwrap_or(0);
        say("disk", left >= LOW, format!("{} GB left. Make room: a meeting takes about 1.5 GB an hour.", left >> 30));
        // A room may well have only sound.
        if let Some(p) = &self.profile { all.push(json!({"what": "cameras", "ok": true, "fix": "", "note": if p.cameras.is_empty() { "No camera is chosen. The meeting has only sound." } else { "" }})) }
        all.push(self.server_row());
        json!({"ready": all.iter().all(|c| c["ok"] == true), "checks": all})
    }
}

/// Tells one text from another, so that nobody writes over what they have not seen.
fn version(text: &str) -> String {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let mut h = DefaultHasher::new();
    text.hash(&mut h);
    format!("{:x}", h.finish())
}
/// A list of words, or the reason it can't be used.
fn words(v: &Value) -> Result<Vec<String>, String> {
    let all: Vec<String> = v.as_array().into_iter().flatten().filter_map(Value::as_str).flat_map(hearing::list).collect();
    hearing::wrong(&all).map_or(Ok(all), Err)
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
