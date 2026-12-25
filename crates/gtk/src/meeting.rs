//! The clerk's console: how the room stands, the picture, three large
//! buttons, the agenda, and the words.
use crate::{column, commands::{self, on, palette, Find}, empty, label, prepare, row, Ui};
use adw::prelude::*;
use gtk::{gdk, glib};
use serde_json::{json, Value};
use std::{cell::{Cell, RefCell}, rc::Rc, time::Instant};
use svale_core::words::{fill, t};

const GO: [(&str, &str); 3] = [("active", "Live now"), ("recess", "Recess"), ("closed", "Closed session")];
const STATES: [&str; 9] = ["recording", "active", "recess", "closed", "idle", "ended", "changing", "away", "practice"];

pub struct Page {
    pub root: gtk::Box, ui: Rc<Ui>,
    band: gtk::Box, what: gtk::Label, more: gtk::Label, watching: gtk::Label, clock: gtk::Label, since: gtk::Label, sign: gtk::Image, end: commands::Button, ready: gtk::Box, ready_part: gtk::Box, words_part: gtk::Box, ready_key: RefCell<String>,
    says: gtk::Box, says_key: RefCell<String>,
    picture: gtk::Picture, sound: gtk::LevelBar, speech: gtk::LevelBar, silent: gtk::Label, heard: Cell<Instant>,
    go: Vec<commands::Button>, speaker: gtk::DropDown, seats: RefCell<Vec<Option<String>>>, seats_key: RefCell<String>, quiet_speaker: Cell<bool>, live_since: Cell<Option<Instant>>,
    agenda: gtk::ListBox, agenda_key: RefCell<String>, next: commands::Button, item: Cell<Option<u64>>, finish: commands::Button, taken_back: Cell<bool>, undo: gtk::Button, from: Cell<Option<Option<u64>>>, moved: Cell<u32>, frame: gtk::AspectFrame, both: gtk::Box, right: gtk::Box, bar: gtk::Box, states: gtk::Box, meters: [gtk::Box; 2], captions_head: gtk::Label, small: Cell<bool>,
    captions: gtk::Box, captions_scroll: gtk::ScrolledWindow, captions_key: RefCell<String>, now: RefCell<Value>,
}

/// Somebody with a seat, as they are named in a list.
pub fn person(seat: &Value) -> String { [seat["name"].as_str(), seat["title"].as_str()].into_iter().flatten().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(", ") }
/// How wide the picture and what is under it are.
const SIDE: i32 = 440;
fn meter(name: &str) -> (gtk::Box, gtk::LevelBar) {
    let bar = gtk::LevelBar::builder().min_value(0.0).max_value(60.0).hexpand(true).valign(gtk::Align::Center).build();
    // A voice sits between -30 and -12 dBFS; above -6 it is about to break.
    for (n, v) in [("low", 48.0), ("high", 54.0), ("full", 60.0)] { bar.add_offset_value(n, v) }
    bar.update_property(&[gtk::accessible::Property::Label(name)]);
    let (r, l) = (row(12), label(name));
    l.set_width_chars(22);
    r.append(&l); r.append(&bar);
    (r, bar)
}

impl Page {
    pub fn new(ui: &Rc<Ui>) -> Rc<Page> {
        let (what, more, watching) = (label(""), label(""), label(""));
        what.add_css_class("what"); more.add_css_class("more"); watching.add_css_class("watching"); watching.set_wrap(false);
        what.set_accessible_role(gtk::AccessibleRole::Status);
        let words = column(0); words.append(&what); words.append(&more); words.set_hexpand(true);
        let (clock, since) = (label(""), label(""));
        clock.add_css_class("clock");
        let times = column(0); times.set_valign(gtk::Align::Center);
        for l in [&clock, &since, &watching] { l.set_wrap(false); l.set_xalign(1.0); times.append(l) }
        let sign = gtk::Image::builder().pixel_size(40).accessible_role(gtk::AccessibleRole::Presentation).build();
        let band = row(18); band.add_css_class("band"); band.append(&sign); band.append(&words); band.append(&times);

        let says = column(8);
        let picture = gtk::Picture::builder().content_fit(gtk::ContentFit::Contain).can_shrink(true).css_classes(["picture"]).build();
        let frame = gtk::AspectFrame::builder().ratio(16.0 / 9.0).obey_child(false).yalign(0.0).child(&picture).height_request(248).build();
        let ((in_row, sound), (speech_row, speech)) = (meter(&t("Sound in")), meter(&t("What the captions hear")));
        let silent = label(&t("No sound comes in. Check the mixer.")); silent.add_css_class("say"); silent.set_visible(false);
        let end = commands::button(ui, "end", &t("End the meeting"), &[]);
        let speaker = gtk::DropDown::from_strings(&[]);
        speaker.set_enable_search(true); speaker.set_hexpand(true);
        speaker.set_expression(Some(gtk::PropertyExpression::new(gtk::StringObject::static_type(), gtk::Expression::NONE, "string")));
        let who = row(12);
        let l = label(&t("Speaking")); l.set_mnemonic_widget(Some(&speaker)); who.append(&l); who.append(&speaker); who.append(&end.button);
        let agenda = gtk::ListBox::builder().selection_mode(gtk::SelectionMode::None).css_classes(["agenda", "boxed-list"]).build();
        let agenda_scroll = gtk::ScrolledWindow::builder().child(&agenda).hscrollbar_policy(gtk::PolicyType::Never).propagate_natural_height(true).min_content_height(120).build();
        let change = commands::icon(ui, "agenda", "document-edit-symbolic", &t("Change the agenda"));
        // Beside the heading, and not over anything that is pressed.
        let undo = gtk::Button::builder().css_classes(["pill"]).action_name("win.undo").tooltip_text("Ctrl Z").visible(false).build();
        let head = row(8); head.set_height_request(36); let h = label(&t("Agenda")); h.add_css_class("title-3"); h.set_hexpand(true); head.append(&h); head.append(&undo); head.append(&change);
        // The agenda is what the clerk works with, and has most of the room.
        let left = column(10); left.append(&who); left.append(&head); left.append(&agenda_scroll); left.set_hexpand(true);
        let captions = column(0); captions.add_css_class("captions");
        let captions_scroll = gtk::ScrolledWindow::builder().child(&captions).hscrollbar_policy(gtk::PolicyType::Never).vexpand(true).min_content_height(150).build();
        let ch = label(&t("Captions")); ch.add_css_class("title-3"); ch.set_margin_top(8);
        let words_part = column(10); words_part.append(&ch); words_part.append(&captions_scroll);
        words_part.set_visible(false);
        // Until the meeting begins: whether it can.
        let (ready, ready_part) = (column(10), column(10));
        let rh = label(&t("Ready for the meeting?")); rh.add_css_class("title-3"); rh.set_margin_top(8);
        let ready_scroll = gtk::ScrolledWindow::builder().child(&ready).hscrollbar_policy(gtk::PolicyType::Never).vexpand(true).min_content_height(150).build();
        ready_part.append(&rh); ready_part.append(&ready_scroll);
        let right = column(10);
        for w in [frame.upcast_ref::<gtk::Widget>(), in_row.upcast_ref(), speech_row.upcast_ref(), ready_part.upcast_ref(), words_part.upcast_ref()] { right.append(w) }
        right.set_size_request(SIDE, -1); right.set_hexpand(false);
        let both = row(24); both.append(&left); both.append(&right); both.set_vexpand(true);
        let body = column(12); body.append(&says); body.append(&silent); body.append(&both);
        body.set_margin_top(16); body.set_margin_bottom(16); body.set_margin_start(20); body.set_margin_end(20);
        // Everything that is done during a meeting, in one place that never moves.
        let bar = gtk::Box::builder().spacing(4).css_classes(["bar", "large"]).build();
        let go: Vec<commands::Button> = [("live", "active"), ("recess", "recess"), ("closed", "closed")].into_iter().map(|(id, to)| commands::button(ui, id, "", &["go", to])).collect();
        let next = commands::button(ui, "next", "", &["suggested-action"]);
        next.button.set_hexpand(true);
        // After the last item there is one thing left to do.
        let finish = commands::button(ui, "end", &t("End the meeting"), &["finish"]);
        finish.button.set_hexpand(true); finish.button.set_visible(false);
        let back = commands::icon(ui, "previous", "go-previous-symbolic", &t("Go back one item"));
        let every = commands::icon(ui, "palette", "system-search-symbolic", &t("Show all commands"));
        // What the room does, and where the agenda is: side by side, and one above the other in a small window.
        let (states, moves) = (row(4), row(4));
        moves.set_hexpand(true);
        for b in &go { states.append(&b.button) }
        for b in [&back, &next.button, &finish.button, &every] { moves.append(b) }
        bar.append(&states); bar.append(&moves);
        let root = column(0); root.append(&band); root.append(&body); root.append(&bar);

        let me = Rc::new(Page { root, ui: ui.clone(), band, what, more, watching, clock, since, sign, end, ready, ready_part, words_part, ready_key: RefCell::default(), says, says_key: RefCell::default(), picture, sound, speech, silent, heard: Cell::new(Instant::now()),
            go, speaker: speaker.clone(), seats: RefCell::default(), seats_key: RefCell::default(), quiet_speaker: Cell::new(false), live_since: Cell::new(None), agenda, agenda_key: RefCell::default(), next,
            item: Cell::new(None), finish, taken_back: Cell::new(false), undo, from: Cell::new(None), moved: Cell::new(0), frame, both, right, bar, states, meters: [in_row, speech_row], captions_head: ch, small: Cell::new(false), captions, captions_scroll, captions_key: RefCell::default(), now: RefCell::new(Value::Null) });
        let my = me.clone();
        speaker.connect_selected_notify(move |d| if !my.quiet_speaker.get() { if let Some(mic) = my.seats.borrow().get(d.selected() as usize) { my.ui.ask(json!({"cmd": "speaker", "mic": mic.clone().unwrap_or_default()})) } });
        let my = me.clone();
        me.agenda.connect_row_activated(move |_, r| my.ui.ask(json!({"cmd": "item", "to": r.index() + 1})));
        let my = me.clone();
        on(ui, "undo", move |u| match my.from.take() {
            Some(was) => { my.taken_back.set(true); my.undo.set_visible(false); u.ask(json!({"cmd": "item", "to": {"undo": was}, "from": my.item.get()})) }
            None => u.say(&t("There is nothing to undo.")),
        });
        for id in ["recess", "closed"] { on(ui, id, move |u| u.ask(json!({"cmd": "go", "to": id}))) }
        let my = me.clone(); on(ui, "live", move |_| my.live());
        on(ui, "item", |u| palette(u, Find::Items));
        on(ui, "speaker", |u| palette(u, Find::Speakers));
        for id in ["next", "previous"] { let my = me.clone(); on(ui, id, move |_| my.step(id)) }
        let my = me.clone(); on(ui, "end", move |_| my.end());
        let my = me.clone(); on(ui, "agenda", move |_| my.edit());
        // The window says by itself when starting has taken too long.
        let my = me.clone();
        glib::timeout_add_seconds_local(2, move || { if my.root.is_mapped() { my.tell_time(); let idle = my.now.borrow()["meeting"]["wanted"] == "idle"; if my.live_since.get().is_some() || idle { let s = my.now.borrow().clone(); my.show(&s) } } glib::ControlFlow::Continue });
        me
    }

    /// Small enough to stand beside the minutes: how the room stands, the agenda, and the last that was said.
    pub fn small(&self, yes: bool) {
        self.small.set(yes);
        let stacked = if yes { gtk::Orientation::Vertical } else { gtk::Orientation::Horizontal };
        self.both.set_orientation(stacked); self.bar.set_orientation(stacked);
        self.states.set_homogeneous(yes);
        for b in &self.go { b.button.set_hexpand(yes) }
        self.right.set_size_request(if yes { -1 } else { SIDE }, -1);
        self.frame.set_visible(!yes); self.captions_head.set_visible(!yes); self.meters[1].set_visible(!yes);
        self.captions_scroll.set_min_content_height(if yes { 76 } else { 100 });
        if yes { self.band.add_css_class("small") } else { self.band.remove_css_class("small") }
        self.sign.set_pixel_size(if yes { 28 } else { 40 });
    }

    /// For ten seconds after the item has changed it can be taken back with one press.
    fn may_undo(self: &Rc<Self>, was: Option<u64>) {
        self.from.set(Some(was));
        self.undo.set_label(&match was { Some(n) => fill("Undo: back to item {}", &[&n]), None => t("Undo") });
        self.undo.set_visible(true);
        let no = self.moved.get().wrapping_add(1);
        self.moved.set(no);
        let me = self.clone();
        glib::timeout_add_seconds_local_once(10, move || if me.moved.get() == no { me.from.set(None); me.undo.set_visible(false) });
    }

    /// From the item the clerk sees, so that it moves once however many press.
    fn step(&self, to: &str) { self.ui.ask(json!({"cmd": "item", "to": to, "from": self.item.get()})) }

    /// The clock on the wall, and for how long it has been like this.
    fn tell_time(&self) {
        let Ok(now) = glib::DateTime::now_local() else { return };
        self.clock.set_label(&now.format("%H:%M").unwrap_or_default());
        let m = &self.now.borrow()["meeting"];
        let minutes = m["since"].as_u64().filter(|_| m["state"].is_string() && m["state"] != "idle").map_or(0, |s| (now.to_unix() as u64).saturating_sub(s / 1000) / 60);
        self.since.set_label(&match (minutes / 60, minutes % 60) { (0, 0) => String::new(), (0, m) => fill("for {} min", &[&m]), (h, m) => fill("for {} h {} min", &[&h, &m]) });
        for l in [&self.since, &self.watching] { l.set_visible(!l.label().is_empty()) }
    }

    /// Out to the public.  After a closed session that is asked about first: the room may not be ready.
    fn live(self: &Rc<Self>) {
        let go = json!({"cmd": "go", "to": "active"});
        if self.now.borrow()["meeting"]["wanted"] != "closed" { return self.ui.ask(go) }
        let sent = self.now.borrow()["server"]["url"].is_string();
        let d = adw::AlertDialog::new(Some(&t("Is the meeting open again?")), Some(&t(if sent { "The public sees and hears the room at once." } else { "The room is recorded at once." })));
        d.add_responses(&[("no", &t("Cancel")), ("yes", &t(if sent { "Go on" } else { "Go on recording" }))]);
        d.set_response_appearance("yes", adw::ResponseAppearance::Suggested);
        d.set_default_response(Some("no")); d.set_close_response("no");
        let u = self.ui.clone();
        d.connect_response(Some("yes"), move |_, _| u.ask(go.clone()));
        d.present(Some(&self.ui.win));
    }

    fn end(self: &Rc<Self>) {
        let idle = self.now.borrow()["meeting"]["wanted"] == "idle";
        if idle && self.now.borrow()["meeting"]["practice"] == true { return self.ui.ask(json!({"cmd": "go", "to": "ended"})) }
        let (asks, about, yes) = if idle { (t("Drop this meeting?"), t("Nothing has been sent or recorded. What you wrote is kept in the form."), t("Drop the meeting")) }
            else { (t("End the meeting?"), t("The broadcast and the recording stop, and the meeting can't be opened again. The public gets the recording when the server has it."), t("End the meeting")) };
        let d = adw::AlertDialog::new(Some(&asks), Some(&about));
        d.add_responses(&[("no", &t("Cancel")), ("yes", &yes)]);
        d.set_response_appearance("yes", adw::ResponseAppearance::Destructive);
        d.set_default_response(Some("no")); d.set_close_response("no");
        let u = self.ui.clone();
        d.connect_response(Some("yes"), move |_, _| u.ask(json!({"cmd": "go", "to": "ended"})));
        d.present(Some(&self.ui.win));
    }

    fn edit(self: &Rc<Self>) {
        let (scroll, view) = prepare::editor(240);
        let old: Vec<String> = self.now.borrow()["meeting"]["agenda"].as_array().into_iter().flatten().filter_map(|i| Some(i["title"].as_str()?.to_string())).collect();
        view.buffer().set_text(&old.join("\n"));
        let (word_scroll, words) = prepare::editor(110);
        words.buffer().set_text(&crate::setup::lines(&self.now.borrow()["meeting"]["words"]));
        words.update_property(&[gtk::accessible::Property::Label(&t("Words in this meeting"))]);
        let both = crate::column(8);
        let how = label(&t(crate::setup::HOW)); how.add_css_class("dim-label");
        let named = label(&t("Words in this meeting")); named.add_css_class("heading"); named.set_margin_top(10);
        for w in [scroll.upcast_ref::<gtk::Widget>(), named.upcast_ref(), how.upcast_ref(), word_scroll.upcast_ref()] { both.append(w) }
        let d = adw::AlertDialog::new(Some(&t("Change the agenda")), Some(&t("One item on each line.")));
        d.set_extra_child(Some(&both));
        d.add_responses(&[("no", &t("Cancel")), ("yes", &t("Save"))]);
        d.set_response_appearance("yes", adw::ResponseAppearance::Suggested); d.set_close_response("no");
        let u = self.ui.clone();
        d.connect_response(Some("yes"), move |_, _| {
            u.ask(json!({"cmd": "agenda", "agenda": prepare::items(&view)}));
            u.ask(json!({"cmd": "words", "words": prepare::items(&words)}));
        });
        d.present(Some(&self.ui.win));
    }

    pub fn picture(&self, jpeg: &str) {
        let Some(b) = svale_core::media::decode(jpeg) else { return };
        if let Ok(x) = gdk::Texture::from_bytes(&glib::Bytes::from_owned(b)) { self.picture.set_paintable(Some(&x)) }
    }
    pub fn level(&self, v: &Value) {
        let input = v["input"].as_f64().unwrap_or(-90.0);
        self.sound.set_value((input + 60.0).clamp(0.0, 60.0));
        self.speech.set_value((v["speech"].as_f64().unwrap_or(-90.0) + 60.0).clamp(0.0, 60.0));
        if input > -70.0 { self.heard.set(Instant::now()) }
        // Off air the station gives silence, so nothing can be told from it.
        self.silent.set_visible(self.now.borrow()["meeting"]["state"] == "active" && self.heard.get().elapsed().as_secs() > 5);
    }

    pub fn show(self: &Rc<Self>, s: &Value) {
        let m = &s["meeting"];
        let (shown, wanted) = (m["state"].as_str(), m["wanted"].as_str().unwrap_or("idle"));
        if shown != Some("active") { self.heard.set(Instant::now()) }
        let (server, practice) = (&s["server"], m["practice"] == true);
        self.live_since.set(self.live_since.get().or(Some(Instant::now())).filter(|_| shown == Some("active")));
        // The stream takes a moment to reach the server.
        let starting = self.live_since.get().is_some_and(|t| t.elapsed().as_secs() < 8);
        let look = match shown { None => "changing", _ if practice => "practice", Some("active") if !server["url"].is_string() => "recording", Some("active") if server["up"] != true => if starting && server["connected"] == true { "changing" } else { "away" }, Some(x) => x };
        for c in STATES { self.band.remove_css_class(c) }
        self.band.add_css_class(look);
        let (what, more) = match shown {
            Some("active") if practice => ("Under way", "Nobody outside sees this."),
            // What the public gets, not what was pressed.
            Some("active") if server["up"] == true => ("Live", "The public sees and hears the room."),
            Some("active") if look == "changing" => ("Starting", "The recording has begun. The picture is on its way to the public."),
            Some("active") if server["url"].is_string() => ("Recording only", "The public sees nothing now. The recording goes on here, and Svale tries again by itself."),
            Some("active") => ("Recording", "The meeting is recorded here. Nothing is sent: no server is chosen."),
            Some("recess") if practice => ("Recess", "Nobody outside sees this."),
            Some("recess") if server["up"] == true => ("Recess", "The public sees the recess picture and hears nothing."),
            Some("recess") => ("Recess", "The public sees nothing, and no sound is recorded."),
            Some("closed") => ("Closed session", "Nothing is sent, recorded or written down."),
            Some(_) => ("Not started", "Nothing is sent or recorded. Only you see the picture below."),
            None => ("Changing", "Wait until it says what the room is."),
        };
        self.sign.set_icon_name(Some(match look { "active" | "recording" => "media-record-symbolic", "away" => "dialog-warning-symbolic", "recess" => "media-playback-pause-symbolic", "closed" => "changes-prevent-symbolic", "changing" => "content-loading-symbolic", "practice" => "applications-games-symbolic", _ => "media-playback-stop-symbolic" }));
        self.what.set_label(&if practice { fill("Practice: {}", &[&t(what)]) } else { t(what) }); 
        // A meeting that has a time: when, and whether that has passed.
        let at = m["at"].as_i64().filter(|_| wanted == "idle" && !practice);
        let late = at.is_some_and(|at| glib::DateTime::now_utc().is_ok_and(|n| n.to_unix() * 1000 > at));
        self.more.set_label(&match at.and_then(crate::at_today) { Some(at) if late => fill("It was to begin at {}. Nothing is sent or recorded yet.", &[&at]), Some(at) => fill("Planned for {}. Nothing is sent or recorded yet.", &[&at]), None => t(more) });
        self.watching.set_label(&s["server"]["watching"].as_u64().filter(|_| server["connected"] == true && wanted != "idle").map_or(String::new(), |n| fill("{} watching", &[&n])));

        for (b, (to, name)) in self.go.iter().zip(GO) {
            let here = wanted == to;
            let words = match (to, wanted) { ("active", "idle") if practice => "Start the practice", ("active", "idle") if !server["url"].is_string() => "Start the recording", ("active", "idle") => "Start the broadcast", ("active", "recess" | "closed") if !server["url"].is_string() => "Go on recording", ("active", "recess" | "closed") => "Go on", ("recess", w) if w != "recess" => "Take a recess", ("active", "active") if practice => "Under way", ("active", "active") if server["up"] != true => "Recording", _ => name };
            b.call(&t(words));
            b.mark("on", here); b.mark("quiet", here && to == "active" && look == "recording"); b.mark("start", !here && to == "active");
        }
        // One thing at a time is the likely one: to go on air, and then the next item.
        self.next.mark("suggested-action", wanted == "active");
        let idle = wanted == "idle";
        self.finish.call(&t(if practice { "End the practice" } else { "End the meeting" }));
        self.end.call(&t(if practice { "End the practice" } else if idle { "Drop the meeting" } else { "End the meeting" }));
        self.ready_part.set_visible(idle); self.words_part.set_visible(!idle);
        let key = m["ready"].to_string();
        if *self.ready_key.borrow() != key { prepare::checks(&self.ready, m["ready"].as_array().map_or(&[], Vec::as_slice)); self.ready_key.replace(key); }
        self.messages(s); self.seats(s); self.list(m); self.words(s);
        self.now.replace(s.clone());
        self.tell_time();
    }

    /// What needs the clerk, above everything else.
    fn messages(self: &Rc<Self>, s: &Value) {
        let key = json!([s["meeting"]["offered"], s["quiet"], s["trouble"], s["problems"]]).to_string();
        if *self.says_key.borrow() == key { return }
        self.says_key.replace(key);
        empty(&self.says);
        let add = |text: String, does: &[(&str, Value)]| {
            let r = row(12); r.add_css_class("say");
            let l = label(&text); l.set_hexpand(true); l.set_accessible_role(gtk::AccessibleRole::Alert); r.append(&l);
            for (name, what) in does { let b = gtk::Button::with_label(&t(name)); let (u, what) = (self.ui.clone(), what.clone()); let my = self.clone(); b.connect_clicked(move |_| if what["to"] == "active" { my.live() } else { u.ask(what.clone()) }); r.append(&b) }
            self.says.append(&r);
        };
        if s["meeting"]["offered"] == true { add(t("Somebody asks for the broadcast to start."), &[("Start", json!({"cmd": "go", "to": "active"})), ("No", json!({"cmd": "decline"}))]) }
        if s["quiet"] == true { add(t("It has been quiet for 10 minutes. Is the meeting still going?"), &[("We are still here", json!({"cmd": "still_here"})), ("Take a recess", json!({"cmd": "go", "to": "recess"}))]) }
        for w in s["trouble"].as_array().into_iter().flatten().filter_map(Value::as_str) { add(t(w), &[]) }
        for p in s["problems"].as_array().into_iter().flatten() { add(format!("{}: {}", p["at"].as_str().unwrap_or_default(), t(p["fix"].as_str().unwrap_or_default())), &[]) }
    }

    fn seats(&self, s: &Value) {
        self.quiet_speaker.set(true);
        // Somebody without a seat stands last in the list while they speak.
        let guest = s["speaking"].as_str().and_then(|m| m.strip_prefix("name:"));
        let key = json!([s["seats"], guest]).to_string();
        if *self.seats_key.borrow() != key {
            self.seats_key.replace(key);
            let all: Vec<&Value> = s["seats"].as_array().into_iter().flatten().collect();
            let names: Vec<String> = std::iter::once(t("Nobody chosen")).chain(all.iter().map(|x| person(x))).chain(guest.map(String::from)).collect();
            self.speaker.set_model(Some(&gtk::StringList::new(&names.iter().map(String::as_str).collect::<Vec<_>>())));
            self.seats.replace(std::iter::once(None).chain(all.iter().map(|x| x["mic"].as_str().map(String::from))).chain(guest.map(|_| s["speaking"].as_str().map(String::from))).collect());
        }
        let on = self.seats.borrow().iter().position(|m| m.as_deref() == s["speaking"].as_str()).unwrap_or(0) as u32;
        if self.speaker.selected() != on { self.speaker.set_selected(on) }
        self.quiet_speaker.set(false);
    }

    fn list(self: &Rc<Self>, m: &Value) {
        let key = json!([m["id"], m["agenda"], m["item"], m["wanted"] == "idle"]).to_string();
        if *self.agenda_key.borrow() == key { return }
        self.agenda_key.replace(key);
        let all: Vec<&Value> = m["agenda"].as_array().into_iter().flatten().collect();
        let on = m["item"].as_u64();
        let was = self.item.replace(on);
        // Another item of the same agenda: not a new meeting, nor a changed list.
        let same = { let old = self.now.borrow(); old["meeting"]["id"] == m["id"] && old["meeting"]["agenda"].as_array().map(Vec::len) == Some(all.len()) };
        if same && was != on && !self.taken_back.replace(false) { self.may_undo(was) } else { self.from.set(None); self.undo.set_visible(false) }
        self.agenda.remove_all();
        self.agenda.set_placeholder(Some(&{ let l = label(&t("No agenda. Paste it in when you have it.")); l.set_margin_top(16); l.set_margin_bottom(16); l.set_margin_start(12); l }));
        let mut here = None;
        for (i, x) in all.iter().enumerate() {
            let r = row(10);
            let n = label(&format!("{}", i + 1)); n.set_width_chars(2);
            let title = label(x["title"].as_str().unwrap_or_default()); title.set_hexpand(true);
            r.append(&n); r.append(&title);
            if let Some(at) = x["at_ms"].as_u64() { let c = label(&crate::at((m["began"].as_u64().unwrap_or(0) + at) as i64)); c.add_css_class("time"); c.set_wrap(false); r.append(&c) }
            let line = gtk::ListBoxRow::builder().child(&r).build();
            if on == Some(i as u64 + 1) { line.add_css_class("now"); here = Some(line.clone()) }
            self.agenda.append(&line);
        }
        let title = |n: u64| all.get(n as usize - 1).and_then(|x| x["title"].as_str()).map(String::from);
        let words = match (on, title(on.unwrap_or(0) + 1)) { (_, None) => t("That was the last item"), (None, Some(x)) => fill("Begin with: {}", &[&x]), (_, Some(x)) => fill("Next: {}", &[&x]) };
        let done = on.is_some() && on == Some(all.len() as u64) && m["wanted"] != "idle";
        self.next.button.set_visible(!done); self.finish.button.set_visible(done); self.end.button.set_visible(!done);
        self.next.call(&if all.is_empty() { t("No agenda") } else { words });
        // The item is kept in view, once the list has its size.
        if let (Some(r), Some(v)) = (here, self.agenda.ancestor(gtk::ScrolledWindow::static_type()).and_downcast::<gtk::ScrolledWindow>()) {
            glib::idle_add_local_once(move || if let (Some(b), Some(p)) = (r.compute_bounds(&v), v.child()) { let _ = p; let a = v.vadjustment(); if b.y() < 0.0 || f64::from(b.y() + b.height()) > a.page_size() { a.set_value(a.value() + f64::from(b.y()) - a.page_size() / 3.0) } });
        }
    }

    fn words(&self, s: &Value) {
        let all: Vec<&Value> = s["lines"].as_array().into_iter().flatten().collect();
        let key = json!([s["line_count"], s["saying"], s["model"]]).to_string();
        if *self.captions_key.borrow() == key { return }
        self.captions_key.replace(key);
        empty(&self.captions);
        let mut who = None;
        for l in all.iter().skip(all.len().saturating_sub(40)) {
            let name = l["speaker"].as_str().unwrap_or_default();
            if who != Some(name) { who = Some(name); if !name.is_empty() { let n = label(name); n.add_css_class("who"); self.captions.append(&n) } }
            self.captions.append(&label(l["text"].as_str().unwrap_or_default()));
        }
        if let Some(x) = s["saying"].as_str().filter(|x| !x.is_empty()) { let l = label(x); l.add_css_class("saying"); self.captions.append(&l) }
        if self.captions.first_child().is_none() { let l = label(&t("Captions come here when somebody speaks.")); l.add_css_class("dim-label"); self.captions.append(&l) }
        let a = self.captions_scroll.vadjustment();
        // Follow the words, unless the clerk has scrolled back to read.
        if a.value() + a.page_size() >= a.upper() - 60.0 { glib::idle_add_local_once(move || a.set_value(a.upper())); }
    }
}
