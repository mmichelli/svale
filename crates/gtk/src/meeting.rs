//! The clerk's console: how the room stands, the picture, three large
//! buttons, the agenda, and the words.
use crate::{column, empty, label, prepare, row, Ui};
use adw::prelude::*;
use gtk::{gdk, glib};
use serde_json::{json, Value};
use std::{cell::{Cell, RefCell}, rc::Rc, time::Instant};
use svale_core::words::{fill, t};

const GO: [(&str, &str); 3] = [("active", "Live now"), ("recess", "Recess"), ("closed", "Closed session")];
const STATES: [&str; 8] = ["active", "recess", "closed", "idle", "ended", "changing", "away", "practice"];

pub struct Page {
    pub root: gtk::Box, ui: Rc<Ui>,
    band: gtk::Box, what: gtk::Label, more: gtk::Label, watching: gtk::Label,
    says: gtk::Box, says_key: RefCell<String>,
    picture: gtk::Picture, sound: gtk::LevelBar, speech: gtk::LevelBar, silent: gtk::Label, heard: Cell<Instant>,
    go: Vec<gtk::Button>, speaker: gtk::DropDown, seats: RefCell<Vec<Option<String>>>, seats_key: RefCell<String>, quiet_speaker: Cell<bool>, live_since: Cell<Option<Instant>>,
    agenda: gtk::ListBox, agenda_key: RefCell<String>, next: gtk::Button, back: gtk::Button, item: Cell<Option<u64>>, items: Cell<usize>,
    captions: gtk::Box, captions_scroll: gtk::ScrolledWindow, captions_key: RefCell<String>, now: RefCell<Value>,
}

fn clock(ms: u64) -> String { let s = ms / 1000; if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{}:{:02}", s / 60, s % 60) } }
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
        let band = row(20); band.add_css_class("band"); band.append(&words); band.append(&watching);

        let says = column(8);
        let picture = gtk::Picture::builder().content_fit(gtk::ContentFit::Contain).can_shrink(true).css_classes(["picture"]).build();
        let frame = gtk::AspectFrame::builder().ratio(16.0 / 9.0).obey_child(false).yalign(0.0).child(&picture).vexpand(true).build();
        let ((in_row, sound), (speech_row, speech)) = (meter(&t("Sound in")), meter(&t("What the captions hear")));
        let silent = label(&t("No sound comes in. Check the mixer.")); silent.add_css_class("say"); silent.set_visible(false);
        let buttons = gtk::Box::builder().orientation(gtk::Orientation::Horizontal).spacing(12).homogeneous(true).build();
        let go: Vec<gtk::Button> = GO.iter().map(|(to, _)| { let b = gtk::Button::builder().css_classes(["go", to]).build(); buttons.append(&b); b }).collect();
        let end = gtk::Button::builder().label(t("End the meeting")).halign(gtk::Align::End).build();
        let speaker = gtk::DropDown::from_strings(&[]);
        speaker.set_enable_search(true); speaker.set_hexpand(true);
        speaker.set_expression(Some(gtk::PropertyExpression::new(gtk::StringObject::static_type(), gtk::Expression::NONE, "string")));
        let who = row(12);
        let l = label(&t("Speaking")); l.set_mnemonic_widget(Some(&speaker)); who.append(&l); who.append(&speaker); who.append(&end);
        let left = column(12);
        for w in [frame.upcast_ref::<gtk::Widget>(), in_row.upcast_ref(), speech_row.upcast_ref(), buttons.upcast_ref(), who.upcast_ref()] { left.append(w) }
        left.set_hexpand(true);

        let agenda = gtk::ListBox::builder().selection_mode(gtk::SelectionMode::None).css_classes(["agenda", "boxed-list"]).build();
        let agenda_scroll = gtk::ScrolledWindow::builder().child(&agenda).hscrollbar_policy(gtk::PolicyType::Never).propagate_natural_height(true).min_content_height(120).max_content_height(330).build();
        let next = gtk::Button::builder().css_classes(["next", "suggested-action"]).hexpand(true).build();
        let next_text = gtk::Label::builder().ellipsize(gtk::pango::EllipsizeMode::End).max_width_chars(12).hexpand(true).build();
        next.set_child(Some(&next_text));
        let back = gtk::Button::builder().label(t("Go back")).build();
        let change = gtk::Button::builder().icon_name("document-edit-symbolic").tooltip_text(t("Change the agenda")).valign(gtk::Align::Center).css_classes(["flat"]).build();
        let head = row(8); let h = label(&t("Agenda")); h.add_css_class("title-3"); h.set_hexpand(true); head.append(&h); head.append(&change);
        let step = row(8); step.append(&next); step.append(&back);
        let captions = column(0); captions.add_css_class("captions");
        let captions_scroll = gtk::ScrolledWindow::builder().child(&captions).hscrollbar_policy(gtk::PolicyType::Never).vexpand(true).min_content_height(150).build();
        let ch = label(&t("Captions")); ch.add_css_class("title-3"); ch.set_margin_top(8);
        let right = column(10);
        for w in [head.upcast_ref::<gtk::Widget>(), agenda_scroll.upcast_ref(), step.upcast_ref(), ch.upcast_ref(), captions_scroll.upcast_ref()] { right.append(w) }
        right.set_size_request(480, -1); right.set_hexpand(false);
        let both = row(24); both.append(&left); both.append(&right); both.set_vexpand(true);
        let body = column(12); body.append(&says); body.append(&silent); body.append(&both);
        body.set_margin_top(16); body.set_margin_bottom(16); body.set_margin_start(20); body.set_margin_end(20);
        let root = column(0); root.append(&band); root.append(&body);

        let me = Rc::new(Page { root, ui: ui.clone(), band, what, more, watching, says, says_key: RefCell::default(), picture, sound, speech, silent, heard: Cell::new(Instant::now()),
            go, speaker: speaker.clone(), seats: RefCell::default(), seats_key: RefCell::default(), quiet_speaker: Cell::new(false), live_since: Cell::new(None), agenda, agenda_key: RefCell::default(), next: next.clone(), back: back.clone(),
            item: Cell::new(None), items: Cell::new(0), captions, captions_scroll, captions_key: RefCell::default(), now: RefCell::new(Value::Null) });
        for (b, (to, _)) in me.go.iter().zip(GO) { let u = ui.clone(); b.connect_clicked(move |_| u.ask(json!({"cmd": "go", "to": to}))); }
        let my = me.clone(); end.connect_clicked(move |_| my.end());
        let my = me.clone(); next.connect_clicked(move |_| my.step("next"));
        let my = me.clone(); back.connect_clicked(move |_| my.step("previous"));
        let my = me.clone(); change.connect_clicked(move |_| my.edit());
        let my = me.clone();
        speaker.connect_selected_notify(move |d| if !my.quiet_speaker.get() { if let Some(mic) = my.seats.borrow().get(d.selected() as usize) { my.ui.ask(json!({"cmd": "speaker", "mic": mic.clone().unwrap_or_default()})) } });
        let my = me.clone();
        me.agenda.connect_row_activated(move |_, r| my.ui.ask(json!({"cmd": "item", "to": r.index() + 1})));
        // Page Down and Page Up are also what a presenter's clicker sends.
        let keys = gtk::EventControllerKey::new();
        keys.set_propagation_phase(gtk::PropagationPhase::Capture);
        let my = me.clone();
        keys.connect_key_pressed(move |_, k, _, m| {
            if !my.root.is_mapped() { return glib::Propagation::Proceed }
            let to = match k { gdk::Key::_1 => 0, gdk::Key::_2 => 1, gdk::Key::_3 => 2, gdk::Key::Page_Down => { my.step("next"); return glib::Propagation::Stop } gdk::Key::Page_Up => { my.step("previous"); return glib::Propagation::Stop } _ => return glib::Propagation::Proceed };
            if !m.contains(gdk::ModifierType::CONTROL_MASK) { return glib::Propagation::Proceed }
            if my.go[to].is_sensitive() { my.go[to].emit_clicked() }
            glib::Propagation::Stop
        });
        ui.win.add_controller(keys);
        // The window says by itself when starting has taken too long.
        let my = me.clone();
        glib::timeout_add_seconds_local(2, move || { if my.root.is_mapped() && my.live_since.get().is_some() { let s = my.now.borrow().clone(); my.show(&s) } glib::ControlFlow::Continue });
        me
    }

    /// From the item the clerk sees, so that it moves once however many press.
    fn step(&self, to: &str) { self.ui.ask(json!({"cmd": "item", "to": to, "from": self.item.get()})) }

    fn end(self: &Rc<Self>) {
        let d = adw::AlertDialog::new(Some(&t("End the meeting?")), Some(&t("The broadcast and the recording stop, and the meeting can't be opened again. The public gets the recording when the server has it.")));
        d.add_responses(&[("no", &t("Cancel")), ("yes", &t("End the meeting"))]);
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
        let look = match shown { None => "changing", _ if practice => "practice", Some("active") if server["up"] != true => if starting && server["connected"] == true { "changing" } else { "away" }, Some(x) => x };
        for c in STATES { self.band.remove_css_class(c) }
        self.band.add_css_class(look);
        let (what, more) = match shown {
            Some("active") if practice => ("Under way", "Nobody outside sees this."),
            // What the public gets, not what was pressed.
            Some("active") if server["up"] == true => ("Live", "The public sees and hears the room."),
            Some("active") if look == "changing" => ("Starting", "The recording has begun. The picture is on its way to the public."),
            Some("active") if server["url"].is_string() => ("Recording only", "The public sees nothing now: the server is away. Svale keeps trying."),
            Some("active") => ("Recording only", "The public sees nothing: no server is chosen."),
            Some("recess") if practice => ("Recess", "Nobody outside sees this."),
            Some("recess") if server["up"] == true => ("Recess", "The public sees the recess picture and hears nothing."),
            Some("recess") => ("Recess", "The public sees nothing, and no sound is recorded."),
            Some("closed") => ("Closed session", "Nothing is sent, recorded or written down."),
            Some(_) => ("Not started", "Nothing is sent or recorded. Only you see the picture below."),
            None => ("Changing", "Wait until it says what the room is."),
        };
        self.what.set_label(&if practice { fill("Practice: {}", &[&t(what)]) } else { t(what) }); self.more.set_label(&t(more));
        self.watching.set_label(&s["server"]["watching"].as_u64().filter(|_| server["connected"] == true).map_or(String::new(), |n| fill("{} watching", &[&n])));

        for (b, (to, name)) in self.go.iter().zip(GO) {
            let here = wanted == to;
            let words = match (to, wanted) { ("active", "idle") if practice => "Start the practice", ("active", "idle") => "Start the broadcast", ("active", "recess" | "closed") => "Go on", ("recess", w) if w != "recess" => "Take a recess", ("closed", w) if w != "closed" => "Close the meeting", ("active", "active") if practice || server["up"] != true => "Under way", _ => name };
            b.set_label(&t(words));
            for (c, on) in [("on", here), ("start", !here && to == "active")] { if on { b.add_css_class(c) } else { b.remove_css_class(c) } }
            b.set_sensitive(!here && !(to == "recess" && wanted == "idle"));
        }
        self.messages(s); self.seats(s); self.list(m); self.words(s);
        self.now.replace(s.clone());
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
            for (name, what) in does { let b = gtk::Button::with_label(&t(name)); let (u, what) = (self.ui.clone(), what.clone()); b.connect_clicked(move |_| u.ask(what.clone())); r.append(&b) }
            self.says.append(&r);
        };
        if s["meeting"]["offered"] == true { add(t("Somebody asks for the broadcast to start."), &[("Start", json!({"cmd": "go", "to": "active"})), ("No", json!({"cmd": "decline"}))]) }
        if s["quiet"] == true { add(t("It has been quiet for 10 minutes. Is the meeting still going?"), &[("We are still here", json!({"cmd": "still_here"})), ("Take a recess", json!({"cmd": "go", "to": "recess"}))]) }
        for w in s["trouble"].as_array().into_iter().flatten().filter_map(Value::as_str) { add(t(w), &[]) }
        for p in s["problems"].as_array().into_iter().flatten() { add(format!("{}: {}", p["at"].as_str().unwrap_or_default(), t(p["fix"].as_str().unwrap_or_default())), &[]) }
    }

    fn seats(&self, s: &Value) {
        self.quiet_speaker.set(true);
        let key = s["seats"].to_string();
        if *self.seats_key.borrow() != key {
            self.seats_key.replace(key);
            let all: Vec<&Value> = s["seats"].as_array().into_iter().flatten().collect();
            let names: Vec<String> = std::iter::once(t("Nobody chosen")).chain(all.iter().map(|x| [x["name"].as_str(), x["title"].as_str()].into_iter().flatten().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(", "))).collect();
            self.speaker.set_model(Some(&gtk::StringList::new(&names.iter().map(String::as_str).collect::<Vec<_>>())));
            self.seats.replace(std::iter::once(None).chain(all.iter().map(|x| x["mic"].as_str().map(String::from))).collect());
        }
        let on = self.seats.borrow().iter().position(|m| m.as_deref() == s["speaking"].as_str()).unwrap_or(0) as u32;
        if self.speaker.selected() != on { self.speaker.set_selected(on) }
        self.quiet_speaker.set(false);
    }

    fn list(&self, m: &Value) {
        let key = json!([m["agenda"], m["item"]]).to_string();
        if *self.agenda_key.borrow() == key { return }
        self.agenda_key.replace(key);
        let all: Vec<&Value> = m["agenda"].as_array().into_iter().flatten().collect();
        let on = m["item"].as_u64();
        self.item.set(on); self.items.set(all.len());
        self.agenda.remove_all();
        self.agenda.set_placeholder(Some(&{ let l = label(&t("No agenda. Paste it in when you have it.")); l.set_margin_top(16); l.set_margin_bottom(16); l.set_margin_start(12); l }));
        let mut here = None;
        for (i, x) in all.iter().enumerate() {
            let r = row(10);
            let n = label(&format!("{}", i + 1)); n.set_width_chars(2);
            let title = label(x["title"].as_str().unwrap_or_default()); title.set_hexpand(true);
            r.append(&n); r.append(&title);
            if let Some(at) = x["at_ms"].as_u64() { let c = label(&clock(at)); c.add_css_class("time"); r.append(&c) }
            let line = gtk::ListBoxRow::builder().child(&r).build();
            if on == Some(i as u64 + 1) { line.add_css_class("now"); here = Some(line.clone()) }
            self.agenda.append(&line);
        }
        let title = |n: u64| all.get(n as usize - 1).and_then(|x| x["title"].as_str()).map(String::from);
        let (words, can) = match (on, title(on.unwrap_or(0) + 1)) { (_, None) => (t("That was the last item"), false), (None, Some(x)) => (fill("Begin with: {}", &[&x]), true), (_, Some(x)) => (fill("Next: {}", &[&x]), true) };
        if let Some(l) = self.next.child().and_downcast::<gtk::Label>() { l.set_label(&words) }
        self.next.set_visible(!all.is_empty()); self.back.set_visible(!all.is_empty());
        self.next.set_sensitive(can); self.back.set_sensitive(on.is_some_and(|n| n > 1));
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
