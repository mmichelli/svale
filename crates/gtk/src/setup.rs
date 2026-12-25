//! The room and the server: cameras, sound, who sits where, and where the
//! public watches.  Nothing is changed until it is saved, and it is saved whole.
use crate::{column, label, prepare::{editor, items}, row, Ui};
use adw::prelude::*;
use gtk::{gio, glib};
use serde_json::{json, Value};
use std::{cell::{Cell, RefCell}, path::PathBuf, rc::Rc};
use svale_core::{profile, words::{fill, t}};

struct Camera { id: adw::EntryRow, source: adw::EntryRow, control: adw::EntryRow, wide: adw::EntryRow, was: Value }
struct Seat { mic: gtk::Entry, name: gtk::Entry, title: gtk::Entry, camera: gtk::DropDown, preset: gtk::Entry, was: Value }

struct Setup {
    words: gtk::TextView, ui: Rc<Ui>, dialog: adw::Dialog, version: RefCell<String>, was: RefCell<Value>, wrong: gtk::Label, save: gtk::Button, loading: Cell<bool>,
    name: adw::EntryRow, sound: adw::EntryRow, cameras: RefCell<Vec<Rc<Camera>>>, camera_box: gtk::Box,
    pictures: Vec<(&'static str, adw::ActionRow, RefCell<Option<String>>, gtk::Button)>,
    seats: RefCell<Vec<Rc<Seat>>>, seat_box: gtk::ListBox, found: RefCell<Vec<Value>>,
}

fn entry(title: &str, text: &str) -> adw::EntryRow { adw::EntryRow::builder().title(title).text(text).build() }
fn text(e: &impl IsA<gtk::Editable>) -> String { e.text().trim().to_string() }
/// Something, or nothing where the field is empty.
fn some(s: String) -> Value { if s.is_empty() { Value::Null } else { s.into() } }
/// A number as a number; anything else goes as it is, and is refused with a reason.
fn number(s: String) -> Value { s.parse::<u8>().map_or_else(|_| some(s), Value::from) }
fn shown(v: &Value) -> String { v.as_str().map_or_else(|| if v.is_null() { String::new() } else { v.to_string() }, String::from) }
fn icon_button(icon: &str, says: &str) -> gtk::Button {
    let b = gtk::Button::builder().icon_name(icon).tooltip_text(says).valign(gtk::Align::Center).css_classes(["flat"]).build();
    b.update_property(&[gtk::accessible::Property::Label(says)]);
    b
}
fn page(stack: &adw::ViewStack, id: &str, title: &str, icon: &str) -> gtk::Box {
    let inside = column(24);
    for f in [gtk::Widget::set_margin_top, gtk::Widget::set_margin_bottom, gtk::Widget::set_margin_start, gtk::Widget::set_margin_end] { f(inside.upcast_ref(), 24) }
    let clamp = adw::Clamp::builder().maximum_size(860).child(&inside).build();
    let scroll = gtk::ScrolledWindow::builder().child(&clamp).hscrollbar_policy(gtk::PolicyType::Never).vexpand(true).build();
    stack.add_titled_with_icon(&scroll, Some(id), title, icon);
    inside
}

/// How a list of words is written.
pub const HOW: &str = "One name or place on each line. Captions get it right when it sounds the same. For a mistake that keeps coming back, write: what is heard = what is right.";

/// Open the setup on one of its pages: `room`, `seats`, `words` or `server`.
pub fn open(ui: &Rc<Ui>, at: &str) {
    let stack = adw::ViewStack::new();
    let (room, sitting, listed, server) = (page(&stack, "room", &t("Room"), "camera-video-symbolic"), page(&stack, "seats", &t("Seats"), "avatar-default-symbolic"), page(&stack, "words", &t("Word list"), "accessories-dictionary-symbolic"), page(&stack, "server", &t("Server"), "network-server-symbolic"));
    let dialog = adw::Dialog::builder().title(t("Room and server")).content_width(860).content_height(720).build();
    let save = gtk::Button::builder().label(t("Save")).css_classes(["suggested-action"]).sensitive(false).build();
    let bar = adw::HeaderBar::builder().title_widget(&adw::ViewSwitcher::builder().stack(&stack).policy(adw::ViewSwitcherPolicy::Wide).build()).build();
    bar.pack_end(&save);
    let wrong = label(""); wrong.add_css_class("say"); wrong.set_visible(false); wrong.set_selectable(true);
    for f in [gtk::Widget::set_margin_top, gtk::Widget::set_margin_start, gtk::Widget::set_margin_end] { f(wrong.upcast_ref(), 16) }
    let all = column(0); all.append(&wrong); all.append(&stack);
    let view = adw::ToolbarView::builder().content(&all).build(); view.add_top_bar(&bar);
    dialog.set_child(Some(&view));

    // The room.
    let general = adw::PreferencesGroup::new();
    let (name, sound) = (entry(&t("The municipality's name"), ""), entry(&t("The sound comes from"), "default"));
    general.add(&name); general.add(&sound);
    let pictures = adw::PreferencesGroup::builder().title(t("Pictures")).build();
    let chosen: Vec<_> = [("logo", t("Logo in the corner")), ("recess", t("Shown in a recess")), ("closed_session", t("Shown when the meeting is closed"))].into_iter().map(|(k, title)| {
        let r = adw::ActionRow::builder().title(title).build();
        pictures.add(&r);
        (k, r, RefCell::new(None), icon_button("edit-clear-symbolic", &t("Use none of my own")))
    }).collect();
    let camera_box = column(18);
    let add_camera = gtk::Button::builder().label(t("Add a camera")).halign(gtk::Align::Start).build();
    for w in [general.upcast_ref::<gtk::Widget>(), camera_box.upcast_ref(), add_camera.upcast_ref(), pictures.upcast_ref()] { room.append(w) }

    // Who sits where.
    let lead = label(&t("The name is shown when the microphone is on, and the camera turns to the preset.")); lead.add_css_class("dim-label");
    let buttons = row(8);
    let (add_seat, paste) = (gtk::Button::with_label(&t("Add a seat")), gtk::Button::with_label(&t("Paste a list")));
    buttons.append(&paste); buttons.append(&add_seat);
    let seat_box = gtk::ListBox::builder().selection_mode(gtk::SelectionMode::None).css_classes(["boxed-list"]).build();
    seat_box.set_placeholder(Some(&{ let l = label(&t("Nobody yet. Paste a list from a spreadsheet: microphone, name and party.")); l.set_margin_top(18); l.set_margin_bottom(18); l.set_margin_start(14); l }));
    for w in [lead.upcast_ref::<gtk::Widget>(), buttons.upcast_ref(), seat_box.upcast_ref()] { sitting.append(w) }

    // Names and places.
    let lead = label(&t(HOW)); lead.add_css_class("dim-label");
    let (scroll, words) = editor(420);
    words.update_property(&[gtk::accessible::Property::Label(&t("Word list"))]);
    for w in [lead.upcast_ref::<gtk::Widget>(), scroll.upcast_ref()] { listed.append(w) }

    let me = Rc::new(Setup { words, ui: ui.clone(), dialog: dialog.clone(), version: RefCell::default(), was: RefCell::new(json!({})), wrong, save: save.clone(), loading: Cell::new(true), name, sound, cameras: RefCell::default(), camera_box, pictures: chosen, seats: RefCell::default(), seat_box, found: RefCell::default() });
    me.server(&server);
    me.watch(&me.name); me.watch(&me.sound);
    me.finder(&me.sound, "sound");
    let my = me.clone(); me.words.buffer().connect_changed(move |_| my.changed());
    for n in 0..me.pictures.len() { me.picture_buttons(n) }
    let my = me.clone(); add_camera.connect_clicked(move |_| { let id = (1..).map(|n: usize| fill("Camera {}", &[&n])).find(|id| my.cameras.borrow().iter().all(|c| text(&c.id) != *id)).unwrap_or_default(); my.add_camera(&json!({"id": id, "source": ""})); my.changed() });
    let my = me.clone(); add_seat.connect_clicked(move |_| { let mic = (1..).map(|n: usize| n.to_string()).find(|n| my.seats.borrow().iter().all(|s| text(&s.mic) != *n)).unwrap_or_default(); let s = my.add_seat(&json!({"mic_id": mic})); my.changed(); s.name.grab_focus(); });
    let my = me.clone(); paste.connect_clicked(move |_| my.paste());
    let my = me.clone(); save.connect_clicked(move |_| my.save());
    // Closing with something unsaved asks first.
    let my = me.clone();
    dialog.connect_close_attempt(move |d| {
        let ask = adw::AlertDialog::new(Some(&t("Save the changes?")), None);
        ask.add_responses(&[("no", &t("Do not save")), ("back", &t("Go back")), ("yes", &t("Save"))]);
        ask.set_response_appearance("yes", adw::ResponseAppearance::Suggested); ask.set_response_appearance("no", adw::ResponseAppearance::Destructive);
        ask.set_default_response(Some("yes")); ask.set_close_response("back");
        let my = my.clone();
        ask.connect_response(None, move |_, r| match r { "no" => my.dialog.force_close(), "yes" => my.save(), _ => {} });
        ask.present(Some(d));
    });
    // The list of devices is there when the clerk looks for it.
    let my = me.clone();
    glib::spawn_future_local(async move {
        let program = std::env::current_exe().unwrap_or_default().with_file_name("svale-media");
        let Ok(p) = gio::Subprocess::newv(&[program.as_os_str(), "--devices".as_ref()], gio::SubprocessFlags::STDOUT_PIPE | gio::SubprocessFlags::STDERR_SILENCE) else { return };
        if let Ok((Some(out), _)) = p.communicate_utf8_future(None).await { my.found.replace(serde_json::from_str(&out).unwrap_or_default()); }
    });
    stack.set_visible_child_name(at);
    me.load();
    dialog.present(Some(&ui.win));
}

pub fn lines(v: &Value) -> String { v.as_array().into_iter().flatten().filter_map(Value::as_str).collect::<Vec<_>>().join("\n") }

impl Setup {
    fn changed(&self) { if !self.loading.get() { self.save.set_sensitive(true); self.dialog.set_can_close(false) } }
    fn watch(self: &Rc<Self>, e: &impl IsA<gtk::Editable>) { let me = self.clone(); e.connect_changed(move |_| me.changed()); }

    fn load(self: &Rc<Self>) {
        let me = self.clone();
        self.ui.station.ask(json!({"cmd": "profile"}), move |r| match r {
            Err(e) => me.ui.say(&e),
            Ok(v) => { me.version.replace(shown(&v["version"])); me.fill(&v["profile"]); if v["profile"].is_object() { me.problems(&v["problems"]) } else { me.name.grab_focus(); } me.loading.set(false) }
        });
    }
    fn fill(self: &Rc<Self>, p: &Value) {
        if !p.is_object() { return }
        self.was.replace(p.clone());
        self.name.set_text(&shown(&p["name"])); self.sound.set_text(&shown(&p["sound"]));
        for (n, (k, _, file, _)) in self.pictures.iter().enumerate() { file.replace(if *k == "logo" { &p["logo"]["file"] } else { &p["slates"][*k] }.as_str().map(String::from)); self.picture_shown(n) }
        self.words.buffer().set_text(&lines(&p["words"]));
        for c in p["camera"].as_array().into_iter().flatten() { self.add_camera(c) }
        for s in p["seat"].as_array().into_iter().flatten() { self.add_seat(s); }
    }
    fn problems(&self, v: &Value) {
        let all: Vec<String> = v.as_array().into_iter().flatten().map(|p| {
            // "seat 3" and "camera a" in the clerk's own words.
            let at = shown(&p["at"]);
            if at.is_empty() { return t(&shown(&p["fix"])) }
            let at = at.strip_prefix("seat ").map(|n| fill("Seat {}", &[&n])).or_else(|| at.strip_prefix("camera ").map(|n| if n.is_empty() { t("A camera") } else { n.to_string() })).unwrap_or(at);
            format!("{at}: {}", t(&shown(&p["fix"])))
        }).collect();
        self.wrong.set_label(&all.join("\n"));
        self.wrong.set_visible(!all.is_empty());
    }

    /// Everything as it stands in the window.  What the window does not show is kept as it was.
    fn read(&self) -> Value {
        let mut p = self.was.borrow().clone();
        (p["name"], p["sound"]) = (text(&self.name).into(), text(&self.sound).into());
        p["words"] = json!(items(&self.words));
        for (k, _, file, _) in &self.pictures {
            let f = file.borrow().clone();
            match (*k, f) {
                ("logo", None) => p["logo"] = Value::Null,
                ("logo", Some(f)) => { if !p["logo"].is_object() { p["logo"] = json!({}) } p["logo"]["file"] = f.into() }
                (k, f) => { if !p["slates"].is_object() { p["slates"] = json!({}) } p["slates"][k] = f.into() }
            }
        }
        p["camera"] = self.cameras.borrow().iter().map(|c| {
            let mut v = c.was.clone();
            (v["id"], v["source"], v["control"], v["wide_preset"]) = (text(&c.id).into(), text(&c.source).into(), some(text(&c.control)), number(text(&c.wide)));
            v
        }).collect();
        p["seat"] = self.seats.borrow().iter().map(|s| {
            let mut v = s.was.clone();
            let camera = s.camera.selected().checked_sub(1).and_then(|n| s.camera.model()?.item(n + 1)).and_downcast::<gtk::StringObject>().map(|o| o.string().to_string());
            (v["mic_id"], v["speaker_name"], v["title_or_party"], v["ptz_camera_id"], v["ptz_preset_id"]) = (text(&s.mic).into(), text(&s.name).into(), text(&s.title).into(), camera.into(), number(text(&s.preset)));
            v
        }).collect();
        p
    }
    fn save(self: &Rc<Self>) {
        self.save.set_sensitive(false);
        let me = self.clone();
        self.ui.station.ask(json!({"cmd": "save_profile", "profile": self.read(), "version": *self.version.borrow()}), move |r| match r {
            Ok(v) if v["saved"] == true => { me.ui.say(&t("The setup is saved.")); me.dialog.force_close() }
            Ok(v) => { me.problems(&v["problems"]); me.save.set_sensitive(true) }
            Err(e) => { me.wrong.set_label(&e); me.wrong.set_visible(true); me.save.set_sensitive(true) }
        });
    }

    /// A button that lists what this computer has, and fills the field with the one chosen.
    fn finder(self: &Rc<Self>, field: &adw::EntryRow, what: &'static str) {
        let b = gtk::MenuButton::builder().icon_name("view-more-symbolic").valign(gtk::Align::Center).css_classes(["flat"]).tooltip_text(t("Found on this computer")).build();
        b.update_property(&[gtk::accessible::Property::Label(&t("Found on this computer"))]);
        let (me, f) = (self.clone(), field.clone());
        b.set_create_popup_func(move |b| {
            let list = column(2);
            let pop = gtk::Popover::builder().child(&list).build();
            let found = me.found.borrow();
            let mine: Vec<_> = found.iter().filter(|d| d["what"] == what).collect();
            if mine.is_empty() { list.append(&label(&t("Nothing was found. Write the address of one on the network, such as rtsp://192.168.1.20/stream."))) }
            for d in mine {
                let one = gtk::Button::builder().label(shown(&d["name"])).css_classes(["flat"]).build();
                let (f, p, s) = (f.clone(), pop.clone(), shown(&d["source"]));
                one.connect_clicked(move |_| { f.set_text(&s); p.popdown() });
                list.append(&one);
            }
            b.set_popover(Some(&pop));
        });
        field.add_suffix(&b);
    }

    fn add_camera(self: &Rc<Self>, v: &Value) {
        let group = adw::PreferencesGroup::builder().title(shown(&v["id"])).build();
        let c = Rc::new(Camera { id: entry(&t("The camera's name"), &shown(&v["id"])), source: entry(&t("The picture comes from"), &shown(&v["source"])), control: entry(&t("Address for turning it, if it can turn"), &shown(&v["control"])), wide: entry(&t("Preset that shows the whole room"), &shown(&v["wide_preset"])), was: v.clone() });
        for e in [&c.id, &c.source, &c.control, &c.wide] { group.add(e); self.watch(e) }
        self.finder(&c.source, "camera");
        let away = icon_button("user-trash-symbolic", &fill("Remove {}", &[&shown(&v["id"])]));
        group.set_header_suffix(Some(&away));
        let (me, g, my) = (self.clone(), group.clone(), c.clone());
        away.connect_clicked(move |_| { me.cameras.borrow_mut().retain(|o| !Rc::ptr_eq(o, &my)); me.camera_box.remove(&g); me.names(); me.changed() });
        // A camera that is given another name keeps its seats.
        let (me, g) = (self.clone(), group.clone());
        c.id.connect_changed(move |e| { g.set_title(&glib::markup_escape_text(&text(e))); me.names() });
        self.cameras.borrow_mut().push(c);
        self.camera_box.append(&group);
        self.names();
    }
    /// The cameras' names in every seat's list, each seat on the one it had.
    fn names(&self) {
        let names: Vec<String> = std::iter::once(t("No camera")).chain(self.cameras.borrow().iter().map(|c| text(&c.id))).collect();
        let list: Vec<&str> = names.iter().map(String::as_str).collect();
        for s in self.seats.borrow().iter() {
            let before = s.camera.model().map_or(0, |m| m.n_items());
            let (at, word) = (s.camera.selected(), s.camera.selected_item().and_downcast::<gtk::StringObject>().map(|o| o.string().to_string()).unwrap_or_default());
            s.camera.set_model(Some(&gtk::StringList::new(&list)));
            // As many as before: one was renamed.  Otherwise the one with the same name.
            let to = if at == 0 { 0 } else if before == list.len() as u32 { at } else { list.iter().skip(1).position(|n| *n == word).map_or(0, |n| n as u32 + 1) };
            s.camera.set_selected(to);
        }
    }

    fn add_seat(self: &Rc<Self>, v: &Value) -> Rc<Seat> {
        let field = |says: &str, now: &Value, wide: i32| { let e = gtk::Entry::builder().placeholder_text(says).tooltip_text(says).text(shown(now)).width_chars(wide).build(); e.update_property(&[gtk::accessible::Property::Label(says)]); e };
        let names: Vec<String> = std::iter::once(t("No camera")).chain(self.cameras.borrow().iter().map(|c| text(&c.id))).collect();
        let camera = gtk::DropDown::from_strings(&names.iter().map(String::as_str).collect::<Vec<_>>());
        camera.set_selected(names.iter().skip(1).position(|n| Some(n.as_str()) == v["ptz_camera_id"].as_str()).map_or(0, |n| n as u32 + 1));
        camera.update_property(&[gtk::accessible::Property::Label(&t("Camera"))]);
        let s = Rc::new(Seat { mic: field(&t("Mic."), &v["mic_id"], 4), name: field(&t("Name"), &v["speaker_name"], 18), title: field(&t("Party or title"), &v["title_or_party"], 12), camera, preset: field(&t("Preset"), &v["ptz_preset_id"], 5), was: v.clone() });
        // The columns stand under each other whatever the camera is called.
        s.camera.set_size_request(165, -1); s.title.set_max_width_chars(12);
        s.mic.set_max_width_chars(6); s.preset.set_max_width_chars(6); s.name.set_hexpand(true);
        let line = row(6);
        for f in [gtk::Widget::set_margin_top, gtk::Widget::set_margin_bottom, gtk::Widget::set_margin_start, gtk::Widget::set_margin_end] { f(line.upcast_ref(), 6) }
        for e in [&s.mic, &s.name, &s.title] { line.append(e); self.watch(e) }
        line.append(&s.camera); line.append(&s.preset); self.watch(&s.preset);
        let me = self.clone(); s.camera.connect_selected_notify(move |_| me.changed());
        let away = icon_button("user-trash-symbolic", &t("Remove the seat")); line.append(&away);
        let r = gtk::ListBoxRow::builder().child(&line).activatable(false).focusable(false).build();
        let (me, my, gone) = (self.clone(), s.clone(), r.clone());
        away.connect_clicked(move |_| { me.seats.borrow_mut().retain(|o| !Rc::ptr_eq(o, &my)); me.seat_box.remove(&gone); me.changed() });
        self.seat_box.append(&r);
        self.seats.borrow_mut().push(s.clone());
        s
    }
    fn paste(self: &Rc<Self>) {
        let ask = adw::AlertDialog::new(Some(&t("Paste a list")), Some(&t("One person on each line: microphone, name and party. The list takes the place of the seats that are there now.")));
        let (scroll, view) = editor(260); scroll.set_min_content_width(480);
        view.buffer().set_text(&self.seats.borrow().iter().map(|s| format!("{}; {}; {}\n", text(&s.mic), text(&s.name), text(&s.title))).collect::<String>());
        ask.set_extra_child(Some(&scroll));
        ask.add_responses(&[("no", &t("Cancel")), ("yes", &t("Use the list"))]);
        ask.set_response_appearance("yes", adw::ResponseAppearance::Suggested); ask.set_close_response("no");
        let me = self.clone();
        ask.connect_response(Some("yes"), move |_, _| {
            let b = view.buffer();
            let old: Vec<profile::Seat> = me.read()["seat"].as_array().into_iter().flatten().filter_map(|v| serde_json::from_value(v.clone()).ok()).collect();
            let new = profile::seats(&b.text(&b.start_iter(), &b.end_iter(), false), &old);
            me.seats.borrow_mut().clear();
            while let Some(r) = me.seat_box.row_at_index(0) { me.seat_box.remove(&r) }
            for s in new { me.add_seat(&json!(s)); }
            me.changed();
        });
        ask.present(Some(&self.dialog));
    }

    fn picture_shown(&self, n: usize) { let (k, r, file, away) = &self.pictures[n]; away.set_visible(file.borrow().is_some()); r.set_subtitle(&glib::markup_escape_text(&file.borrow().clone().unwrap_or_else(|| if *k == "logo" { t("None") } else { t("Svale's own") }))) }
    fn picture_buttons(self: &Rc<Self>, n: usize) {
        let choose = gtk::Button::builder().label(t("Choose")).valign(gtk::Align::Center).build();
        let away = &self.pictures[n].3;
        let r = &self.pictures[n].1;
        r.add_suffix(away); r.add_suffix(&choose);
        self.picture_shown(n);
        let me = self.clone(); away.connect_clicked(move |_| { me.pictures[n].2.replace(None); me.picture_shown(n); me.changed() });
        let me = self.clone();
        choose.connect_clicked(move |_| {
            let only = gtk::FileFilter::new(); for m in ["image/png", "image/jpeg", "image/svg+xml"] { only.add_mime_type(m) }
            let (d, me) = (gtk::FileDialog::builder().title(t("Choose a picture")).default_filter(&only).build(), me.clone());
            glib::spawn_future_local(async move {
                let Some(from) = d.open_future(Some(&me.ui.win)).await.ok().and_then(|f| f.path()) else { return };
                let Some(name) = from.file_name().and_then(|n| n.to_str()) else { return };
                // A copy beside the setup, so that the original can be moved or lost.  One already there is never written over.
                let folder = PathBuf::from(shown(&me.ui.now.borrow()["profile_folder"]));
                let mut to = name.to_string();
                for k in 2.. { if !folder.join(&to).exists() || folder.join(&to) == from { break } to = format!("{k}-{name}") }
                let copied = if folder.join(&to) == from { Ok(0) } else { std::fs::create_dir_all(&folder).and_then(|()| std::fs::copy(&from, folder.join(&to))) };
                match copied { Ok(_) => { me.pictures[n].2.replace(Some(to)); me.picture_shown(n); me.changed() } Err(e) => me.ui.say(&fill("The picture can't be copied: {}", &[&e])) }
            });
        });
    }

    /// Where the public watches.  Connecting takes effect at once and has its own button.
    fn server(self: &Rc<Self>, page: &gtk::Box) {
        let state = label(""); state.add_css_class("title-3");
        let more = label("");
        let group = adw::PreferencesGroup::builder().description(t("The address and the key were shown when the municipality was added on the server.")).build();
        let url = entry(&t("Address, such as https://moter.kommune.no"), self.ui.now.borrow()["server"]["url"].as_str().unwrap_or_default());
        let key = adw::PasswordEntryRow::builder().title(t("The room's key")).build();
        group.add(&url); group.add(&key);
        let connect = gtk::Button::builder().label(t("Connect")).halign(gtk::Align::Start).css_classes(["suggested-action", "pill"]).sensitive(false).build();
        for w in [state.upcast_ref::<gtk::Widget>(), more.upcast_ref(), group.upcast_ref(), connect.upcast_ref()] { page.append(w) }
        for e in [url.upcast_ref::<gtk::Editable>(), key.upcast_ref()] { let (u, k, c) = (url.clone(), key.clone(), connect.clone()); e.connect_changed(move |_| c.set_sensitive(!text(&u).is_empty() && !text(&k).is_empty())); }
        let (me, u, k) = (self.clone(), url, key);
        connect.connect_clicked(move |_| {
            let (my, k2) = (me.clone(), k.clone());
            me.ui.station.ask(json!({"cmd": "server", "url": text(&u), "key": text(&k)}), move |r| match r { Ok(_) => k2.set_text(""), Err(e) => { my.wrong.set_label(&e); my.wrong.set_visible(true) } });
        });
        let me = self.clone();
        let tell = move || {
            let s = me.ui.now.borrow();
            let v = &s["server"];
            let why = shown(&v["why"]);
            let (a, b) = if !v["url"].is_string() { (t("No server is chosen"), t("Meetings are recorded on this computer, and nobody outside can watch.")) }
                else if v["connected"] == true { let n = s["to_send"].as_u64().unwrap_or(0); (t("Connected"), if n > 0 { fill("{} recordings are on their way to the server.", &[&n]) } else { t("The public can watch when you start the broadcast.") }) }
                else { (t("Not connected"), if why.is_empty() { t("Trying again.") } else { t(&why) }) };
            state.set_label(&a); more.set_label(&b);
        };
        tell();
        let d = self.dialog.downgrade();
        glib::timeout_add_seconds_local(1, move || if d.upgrade().is_some_and(|d| d.is_mapped()) { tell(); glib::ControlFlow::Continue } else { glib::ControlFlow::Break });
    }
}
