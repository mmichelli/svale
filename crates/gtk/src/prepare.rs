//! Between meetings: name the next one, paste its agenda, and see whether
//! everything is ready.
use crate::{column, commands, empty, label, row, Ui};
use adw::prelude::*;
use gtk::{gdk, glib};
use serde_json::{json, Value};
use std::{cell::{Cell, RefCell}, rc::Rc};
use svale_core::words::{fill, t};

/// What stands in the form: a name, the agenda and the words.
type Form = (String, Vec<String>, Vec<String>);

pub struct Page { pub root: gtk::Box, ui: Rc<Ui>, plans: gtk::Box, planned: RefCell<Vec<Value>>, chosen: Cell<Option<i64>>, offered: Cell<Option<i64>>, filled: RefCell<Form>, before: gtk::Box, before_key: RefCell<String>, checks: gtk::Box, verdict: gtk::Label, asked: Cell<bool>, title: gtk::Entry, agenda: gtk::TextView, words: gtk::TextView, known: Cell<bool>, connected: Cell<bool>, idle: Cell<bool>, both: gtk::Box, side: gtk::Box, go: commands::Button, setup: commands::Button }

pub fn items(view: &gtk::TextView) -> Vec<String> {
    let b = view.buffer();
    b.text(&b.start_iter(), &b.end_iter(), false).lines().map(|l| l.split_whitespace().collect::<Vec<_>>().join(" ")).filter(|l| !l.is_empty()).collect()
}
pub fn editor(tall: i32) -> (gtk::ScrolledWindow, gtk::TextView) {
    let v = gtk::TextView::builder().wrap_mode(gtk::WrapMode::WordChar).left_margin(12).right_margin(12).top_margin(10).bottom_margin(10).pixels_below_lines(6).accepts_tab(false).build();
    (gtk::ScrolledWindow::builder().child(&v).min_content_height(tall).css_classes(["card"]).build(), v)
}

impl Page {
    pub fn new(ui: &Rc<Ui>) -> Rc<Page> {
        let title = gtk::Entry::builder().text(t("Untitled meeting")).css_classes(["title-entry"]).activates_default(true).build();
        let (scroll, agenda) = editor(260);
        let before = column(10); before.set_margin_bottom(14);
        let form = column(8);
        let named = label(&t("Name")); named.set_mnemonic_widget(Some(&title));
        let listed = label(&t("Agenda, one item on each line")); listed.set_mnemonic_widget(Some(&agenda)); listed.set_margin_top(10);
        let (word_scroll, words) = editor(110);
        let word_box = column(6); let how = label(&t(crate::setup::HOW)); how.add_css_class("dim-label"); word_box.append(&how); word_box.append(&word_scroll);
        words.update_property(&[gtk::accessible::Property::Label(&t("Words in this meeting"))]);
        let more = gtk::Expander::builder().label(t("Words in this meeting")).child(&word_box).margin_top(6).build();
        let plans = column(6); plans.set_margin_bottom(8);
        let heading = label(&t("Next meeting")); heading.add_css_class("title-1");
        let calm = label(&t("Nothing is sent until you start the broadcast.")); calm.add_css_class("dim-label");
        for w in [heading.upcast_ref::<gtk::Widget>(), plans.upcast_ref(), named.upcast_ref(), title.upcast_ref(), listed.upcast_ref(), scroll.upcast_ref(), more.upcast_ref(), calm.upcast_ref()] { form.append(w) }
        form.set_hexpand(true);

        let (checks, verdict) = (column(10), label(""));
        verdict.add_css_class("title-3");
        let again = commands::button(ui, "check", &t("Check again"), &["pill"]).button;
        again.set_halign(gtk::Align::Start);
        let side = column(12);
        for w in [before.upcast_ref::<gtk::Widget>(), verdict.upcast_ref(), checks.upcast_ref(), again.upcast_ref()] { side.append(w) }
        side.set_size_request(380, -1); side.set_hexpand(false);
        let both = row(40);
        both.append(&form); both.append(&side);
        let clamp = adw::Clamp::builder().maximum_size(1100).child(&both).margin_top(28).margin_bottom(28).margin_start(24).margin_end(24).build();
        let page = gtk::ScrolledWindow::builder().child(&clamp).hscrollbar_policy(gtk::PolicyType::Never).vexpand(true).build();
        let bar = gtk::Box::builder().spacing(4).halign(gtk::Align::Center).css_classes(["bar"]).build();
        let setup = commands::button(ui, "setup", &t("Room and server"), &["flat"]);
        let practise = commands::button(ui, "practise", &t("Practise"), &["flat"]).button;
        practise.set_tooltip_text(Some(&t("Everything works as in a meeting, but nobody outside sees it and nothing is kept.")));
        let all = commands::button(ui, "palette", &t("Show all commands"), &["flat"]);
        let go = commands::button(ui, "new", &t("Get ready"), &["suggested-action"]);
        for b in [&all.button, &setup.button, &practise, &go.button] { bar.append(b) }
        let root = column(0); root.append(&page); root.append(&bar);

        let me = Rc::new(Page { root, ui: ui.clone(), before_key: RefCell::default(), plans, planned: RefCell::default(), chosen: Cell::new(None), offered: Cell::new(None), filled: RefCell::new((title.text().into(), vec![], vec![])), before, checks, verdict, asked: Cell::new(false), title: title.clone(), agenda: agenda.clone(), words: words.clone(), known: Cell::new(false), connected: Cell::new(false), idle: Cell::new(false), both, side, go, setup });
        // GTK does not go from an entry back into a list.
        let back = gtk::EventControllerKey::new();
        back.set_propagation_phase(gtk::PropagationPhase::Capture);
        let my = me.clone();
        back.connect_key_pressed(move |_, key, _, held| {
            let list = my.plans.last_child().and_downcast::<gtk::ListBox>();
            let back = key == gdk::Key::ISO_Left_Tab || (key == gdk::Key::Tab && held.contains(gdk::ModifierType::SHIFT_MASK));
            match list.and_then(|l| l.row_at_index(0)).filter(|_| back) { Some(r) => { r.grab_focus(); glib::Propagation::Stop } None => glib::Propagation::Proceed }
        });
        title.add_controller(back);
        let (my, name) = (me.clone(), title);
        commands::on(ui, "new", move |u| {
            // Once, however many times it is pressed.
            commands::enable(u, "new", false);
            let (u, my) = (u.clone(), my.clone());
            u.clone().station.ask(json!({"cmd": "new", "title": name.text().as_str(), "agenda": items(&agenda), "words": items(&words), "plan": my.chosen.get()}), move |r| {
                match r { Ok(_) => { my.offered.set(None); my.fill(None, (my.title.text().into(), vec![], vec![])); my.asked.set(false) } Err(e) => { commands::offer(&u, &u.now.borrow()); u.say(&e) } }
            });
        });
        commands::on(ui, "practise", |u| u.ask(json!({"cmd": "new", "title": t("Practice"), "practice": true, "agenda": [t("The first item"), t("The second item"), t("The third item")]})));
        let my = me.clone();
        commands::on(ui, "check", move |_| my.check());
        me
    }

    pub fn show(self: &Rc<Self>, s: &Value) {
        if !self.asked.replace(true) { self.check(); self.title.grab_focus(); }
        let known = s["organisation"].is_string();
        // The first time there is one thing to do.
        let connected = s["server"]["connected"] == true;
        if (known && !self.known.replace(known)) || self.connected.replace(connected) != connected { self.check() }
        // One that was dropped before it began is here again, as it was written.
        if self.idle.replace(false) && s["meeting"]["files"] == 0 && s["meeting"]["practice"] != true && items(&self.agenda).is_empty() {
            let m = &s["meeting"];
            let titles = m["agenda"].as_array().into_iter().flatten().filter_map(|i| Some(i["title"].as_str()?.to_string())).collect();
            self.fill(m["plan"].as_i64(), (m["title"].as_str().unwrap_or_default().into(), titles, strings(&m["words"])));
            // It is the clerk's now, and is not written over.
            self.filled.replace(Form::default());
        }
        self.offer(s["plans"].as_array().map_or(&[], Vec::as_slice));
        self.setup.call(&t(if known { "Room and server" } else { "Set up the room" }));
        self.setup.mark("suggested-action", !known); self.setup.mark("flat", known); self.go.mark("suggested-action", known);
        let key = json!([s["meeting"]["id"], s["meeting"]["wanted"], s["meeting"]["files"], s["meeting"]["to_send"], s["meeting"]["delivered"], s["meeting"]["after"], s["server"]["connected"], s["server"]["url"]]).to_string();
        if *self.before_key.borrow() != key { last(&self.ui, &self.before, s); self.before_key.replace(key); }
    }

    fn form(&self) -> Form { (self.title.text().trim().into(), items(&self.agenda), items(&self.words)) }
    fn fill(&self, plan: Option<i64>, f: Form) {
        self.title.set_text(&f.0);
        self.agenda.buffer().set_text(&f.1.join("\n"));
        self.words.buffer().set_text(&f.2.join("\n"));
        self.chosen.set(plan);
        self.filled.replace(self.form());
    }

    /// The meetings in the timetable.  The one that is today is filled in by itself, unless the clerk has written something.
    fn offer(self: &Rc<Self>, plans: &[Value]) {
        if *self.planned.borrow() == plans { return }
        self.planned.replace(plans.to_vec());
        let id = |p: &Value| p["id"].as_i64();
        let untouched = self.form() == *self.filled.borrow();
        // What was chosen may have been changed, moved or cancelled.
        let now = plans.iter().find(|p| self.chosen.get().is_some() && id(p) == self.chosen.get());
        if self.chosen.get().is_some() && now.is_none() { if untouched { self.fill(None, (t("Untitled meeting"), vec![], vec![])) } else { self.chosen.set(None) } }
        // Offered by itself once: the clerk may have chosen another meeting.
        let first = plans.first().filter(|p| self.chosen.get().is_none() && today(p) && self.offered.replace(id(p)) != id(p));
        if let (true, Some(p)) = (untouched, now.or(first)) { self.fill(id(p), planned(p)) }
        self.list();
    }
    fn list(self: &Rc<Self>) {
        empty(&self.plans);
        let plans = self.planned.borrow();
        if plans.is_empty() { return }
        let from = label(&t("From the timetable")); from.add_css_class("heading"); self.plans.append(&from);
        let list = gtk::ListBox::builder().selection_mode(gtk::SelectionMode::None).css_classes(["boxed-list", "plans"]).build();
        list.update_property(&[gtk::accessible::Property::Label(&t("From the timetable"))]);
        // Tab goes past the list, the arrows move in it, and Enter or a click chooses.  GTK has had this since 4.18.
        let item = list.find_property("tab-behavior").and_then(|p| glib::EnumClass::with_type(p.value_type())?.to_value_by_nick("item"));
        if let Some(item) = item { list.set_property_from_value("tab-behavior", &item) }
        let shown = plans.len().min(4);
        for p in &plans[..shown] {
            let r = row(12);
            let name = label(p["title"].as_str().unwrap_or_default()); name.set_hexpand(true);
            let when = label(&[crate::when(p["at"].as_i64().unwrap_or(0)), p["room"].as_str().unwrap_or_default().into()].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(", ")); when.add_css_class("dim-label"); when.set_xalign(1.0);
            r.append(&name); r.append(&when);
            list.append(&r);
        }
        list.append(&label(&t("Another meeting")));
        let at = plans[..shown].iter().position(|p| self.chosen.get().is_some() && p["id"].as_i64() == self.chosen.get());
        for n in 0..=shown {
            let Some(r) = list.row_at_index(n as i32) else { continue };
            let here = n == at.unwrap_or(shown);
            if here { r.add_css_class("now") }
            r.update_state(&[gtk::accessible::State::Selected(Some(here))]);
        }
        let me = self.clone();
        list.connect_row_activated(move |_, r| {
            let plan = me.planned.borrow().get(r.index() as usize).filter(|_| (r.index() as usize) < shown).cloned();
            match plan {
                Some(p) => return if me.chosen.get() != p["id"].as_i64() { me.choose(&p) },
                // What was planned goes; what the clerk wrote stays.
                None if me.form() == *me.filled.borrow() => me.fill(None, (t("Untitled meeting"), vec![], vec![])),
                None => me.chosen.set(None),
            }
            me.list(); me.title.grab_focus();
        });
        self.plans.append(&list);
    }
    fn choose(self: &Rc<Self>, p: &Value) {
        let (id, form) = (p["id"].as_i64(), planned(p));
        if self.form() == *self.filled.borrow() || self.form().1.is_empty() { self.fill(id, form); self.list(); self.title.grab_focus(); return }
        let d = adw::AlertDialog::new(Some(&t("Use the planned meeting?")), Some(&t("It takes the place of what you have written.")));
        d.add_responses(&[("no", &t("Keep what I wrote")), ("yes", &t("Use the planned one"))]);
        d.set_default_response(Some("no")); d.set_close_response("no");
        let me = self.clone();
        d.connect_response(None, move |_, r| { if r == "yes" { me.fill(id, form.clone()) } me.list(); me.title.grab_focus(); });
        d.present(Some(&self.ui.win));
    }

    /// With little room what is to be checked stands under the form.
    pub fn small(&self, yes: bool) {
        self.both.set_orientation(if yes { gtk::Orientation::Vertical } else { gtk::Orientation::Horizontal });
        self.side.set_size_request(if yes { -1 } else { 380 }, -1);
    }

    /// A meeting stands ready, and may be dropped.
    pub fn waits(&self, s: &Value) { self.idle.set(s["meeting"]["wanted"] == "idle") }

    fn check(self: &Rc<Self>) {
        self.verdict.set_label(&t("Checking"));
        let me = self.clone();
        // The window first, then the question: the station takes a moment over it.
        glib::idle_add_local_once(move || {
            let my = me.clone();
            me.ui.station.ask(json!({"cmd": "check"}), move |r| {
                let Ok(v) = r else { my.asked.set(false); return };
                empty(&my.checks);
                let all = v["checks"].as_array().cloned().unwrap_or_default();
                let wrong = all.iter().filter(|c| c["ok"] != true).count();
                my.verdict.set_label(&if wrong == 0 { t("Everything is in place.") } else { fill("{} to put right before the meeting", &[&wrong]) });
                // What is in order is counted; what is not, and what is good to know, is told.
                let (fine, told): (Vec<Value>, Vec<Value>) = all.into_iter().partition(|c| c["ok"] == true && c["what"] != "Server" && c["note"].as_str().unwrap_or_default().is_empty());
                checks(&my.checks, &told);
                if !fine.is_empty() { my.checks.append(&line(true, false, &fill("{} other things are in order", &[&fine.len()]), "")) }
                if wrong > 0 { return }
                let next = label(&t("The picture and the sound are tested when you press Get ready.")); next.add_css_class("dim-label"); next.set_max_width_chars(44);
                my.checks.append(&next);
            });
        });
    }
}

fn strings(v: &Value) -> Vec<String> { v.as_array().into_iter().flatten().filter_map(|s| Some(s.as_str()?.to_string())).collect() }
fn planned(p: &Value) -> Form { (p["title"].as_str().unwrap_or_default().into(), strings(&p["agenda"]), strings(&p["words"])) }
fn today(p: &Value) -> bool { crate::days_to(p["at"].as_i64().unwrap_or(0)) == Some(0) }

/// How far the last meeting has come, and what is left to do.  Never more is said than is known.
fn last(ui: &Rc<Ui>, into: &gtk::Box, s: &Value) {
    empty(into);
    let (m, server) = (&s["meeting"], &s["server"]);
    if m["wanted"] != "ended" || m["files"].as_u64().unwrap_or(0) == 0 { return }
    let heading = label(&fill("Last meeting: {}", &[&m["title"].as_str().unwrap_or_default()])); heading.add_css_class("title-3");
    into.append(&heading);
    let step = |done: bool, what: String, more: &str, does: Option<(&str, String)>| {
        let r = line(true, !done, &what, more);
        if let Some((name, to)) = does {
            let b = gtk::Button::builder().label(t(name)).valign(gtk::Align::Start).build();
            let u = ui.clone();
            b.connect_clicked(move |_| open(&u, &to));
            r.append(&b);
        }
        into.append(&r);
    };
    let folder = m["folder"].as_str().unwrap_or_default();
    step(true, t("Recorded on this computer"), "", Some(("Open the folder", folder.into())));
    let Some(url) = server["url"].as_str() else { return };
    let left = m["to_send"].as_u64().unwrap_or(0);
    let away = if server["connected"] == true { String::new() } else { t("The server does not answer now. The rest is sent by itself when it does.") };
    if m["delivered"] != true { return step(false, if left > 0 { fill("{} recordings on their way to the server", &[&left]) } else { t("On its way to the server") }, &away, None) }
    step(true, t("Safe on the server"), "", None);
    let a = &m["after"];
    if !a.is_object() { return }
    let id = a["id"].as_str().unwrap_or_default();
    if a["withdrawn"] == true { return step(true, t("Withdrawn: the public does not have it"), "", None) }
    if a["out"] == true { step(true, t("The public has the video"), "", Some(("See the page", format!("{url}/m/{id}")))) }
    else if a["made"] == true { step(true, t("The video is made, and is not shown to the public"), "", None) }
    else { step(false, t("The server is making the video"), "", None) }
    if a["checked"] == true { step(true, t("The captions are checked"), "", None) }
    else {
        let days = a["days"].as_i64().map_or(String::new(), |d| match d { d if d < 1 => t("They should have been checked by now."), 1 => t("Today is the last day to do it."), d => fill("{} days are left to do it.", &[&d]) });
        step(false, t("The captions are to be checked"), &days, Some(("Check the captions", format!("{url}/admin?m={id}"))))
    }
}
/// A folder, or a page in the browser.
fn open(ui: &Rc<Ui>, to: &str) {
    let u = ui.clone();
    let name = to.to_string();
    let opened = move |r: Result<(), glib::Error>| if r.is_err() { u.say(&fill("This can't be opened from here: {}", &[&name])) };
    let nothing = gtk::gio::Cancellable::NONE;
    if to.starts_with("http") { gtk::UriLauncher::new(to).launch(Some(&ui.win), nothing, opened) }
    else { gtk::FileLauncher::new(Some(&gtk::gio::File::for_path(to))).launch(Some(&ui.win), nothing, opened) }
}

/// Things that have been looked at, each with what to do or to know about it.
pub fn checks(into: &gtk::Box, all: &[Value]) {
    empty(into);
    for c in all {
        let text = |k: &str| c[k].as_str().unwrap_or_default();
        let ok = c["ok"] == true;
        into.append(&line(ok, !text("note").is_empty(), &t(text("what")), &if ok { t(text("note")) } else { text("fix").lines().map(t).collect::<Vec<_>>().join("\n") }));
    }
}
fn line(ok: bool, note: bool, what: &str, more: &str) -> gtk::Box {
    let r = row(10);
    let (icon, class, says) = match (ok, note) { (true, true) => ("dialog-information-symbolic", "accent", "Good to know"), (true, false) => ("object-select-symbolic", "success", "In order"), _ => ("dialog-warning-symbolic", "error", "To put right") };
    let icon = gtk::Image::builder().icon_name(icon).valign(gtk::Align::Start).margin_top(3).css_classes([class]).build();
    icon.update_property(&[gtk::accessible::Property::Label(&t(says))]);
    let words = column(2); words.set_hexpand(true);
    let what = label(what);
    if !ok { what.add_css_class("heading") }
    words.append(&what);
    if !more.is_empty() { let l = label(more); l.set_selectable(true); l.set_max_width_chars(44); words.append(&l) }
    r.append(&icon); r.append(&words);
    r
}
