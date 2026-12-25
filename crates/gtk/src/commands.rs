//! What can be done, by button, by key, and by typing its name.  The list,
//! the names and the keys are shared by every window ([`svale_core::keys`]);
//! here each one is a window action of the same name.
use crate::{column, row, Ui};
use adw::prelude::*;
use gtk::{gdk, gio, glib, pango::EllipsizeMode};
use serde_json::{json, Value};
use std::{cell::{Cell, RefCell}, path::PathBuf, rc::Rc, time::SystemTime};
use svale_core::{keys::{self, Key, Keymap, Press}, words::{fill, t}};

/// A button on the bar: what it does, and its key beside it.
pub struct Button { pub button: gtk::Button, name: gtk::Label }
impl Button {
    pub fn call(&self, name: &str) { self.name.set_label(name) }
    pub fn mark(&self, class: &str, on: bool) { if on { self.button.add_css_class(class) } else { self.button.remove_css_class(class) } }
}
/// A button that shows an action's key: beside its name, or else in its tooltip.
struct Shown { id: &'static str, button: gtk::Button, beside: Option<gtk::Label>, tip: String }
/// The keys as they are now, and where they are shown.
#[derive(Default)]
pub struct Keys { map: RefCell<Keymap>, shown: RefCell<Vec<Shown>>, narrow: Cell<bool> }

/// What `id` does in this window.
pub fn on(ui: &Rc<Ui>, id: &'static str, does: impl Fn(&Rc<Ui>) + 'static) {
    debug_assert!(keys::ACTIONS.iter().any(|a| a.id == id), "{id}");
    let action = gio::SimpleAction::new(id, None);
    let u = ui.clone();
    action.connect_activate(move |_, _| does(&u));
    ui.win.add_action(&action);
}
fn action(ui: &Ui, id: &str) -> Option<gio::SimpleAction> { ui.win.lookup_action(id).and_downcast() }
pub fn enable(ui: &Ui, id: &str, yes: bool) { if let Some(a) = action(ui, id) { a.set_enabled(yes) } }
/// Offer what can be done now, and nothing else.
pub fn offer(ui: &Ui, state: &Value) { for a in keys::ACTIONS { enable(ui, a.id, keys::can(a.id, state)) } }
fn run(ui: &Ui, id: &str) { let _ = WidgetExt::activate_action(&ui.win, &format!("win.{id}"), None); }

/// A button for the bar.
pub fn button(ui: &Ui, id: &'static str, name: &str, classes: &[&str]) -> Button {
    let (words, key) = (gtk::Label::builder().label(name).ellipsize(if id == "next" { EllipsizeMode::End } else { EllipsizeMode::None }).build(), gtk::Label::builder().css_classes(["key"]).build());
    let both = gtk::Box::builder().spacing(9).halign(gtk::Align::Center).build();
    both.append(&words); both.append(&key);
    let button = gtk::Button::builder().child(&both).action_name(format!("win.{id}")).css_classes(classes.iter().copied().chain(["act"]).collect::<Vec<_>>()).build();
    ui.keys.shown.borrow_mut().push(Shown { id, button: button.clone(), beside: Some(key), tip: String::new() });
    Button { button, name: words }
}
/// A button with only a picture: its name and its key are in the tooltip.
pub fn icon(ui: &Ui, id: &'static str, icon: &str, name: &str) -> gtk::Button {
    let button = gtk::Button::builder().icon_name(icon).tooltip_text(name).valign(gtk::Align::Center).action_name(format!("win.{id}")).css_classes(["flat"]).build();
    button.update_property(&[gtk::accessible::Property::Label(name)]);
    ui.keys.shown.borrow_mut().push(Shown { id, button: button.clone(), beside: None, tip: name.into() });
    button
}

fn file(ui: &Ui) -> PathBuf { ui.dir.join(keys::FILE) }
fn load(ui: &Ui) {
    let (map, wrong) = Keymap::load(&file(ui), false);
    for s in &*ui.keys.shown.borrow() {
        let key = map.shown(s.id);
        match &s.beside {
            Some(label) => { label.set_label(&key); label.set_visible(!key.is_empty() && !ui.keys.narrow.get()) }
            None if key.is_empty() => s.button.set_tooltip_text(Some(&s.tip)),
            None => s.button.set_tooltip_text(Some(&format!("{} ({key})", s.tip))),
        }
        s.button.update_property(&[gtk::accessible::Property::KeyShortcuts(&key)]);
    }
    ui.keys.map.replace(map);
    if let Some(first) = wrong.first() { ui.say(&fill("A line in the file with your shortcuts was skipped: {}", &[first])) }
}

/// With little room the buttons keep their names, and leave out the keys.
pub fn narrow(ui: &Ui, yes: bool) {
    ui.keys.narrow.set(yes);
    for l in ui.keys.shown.borrow().iter().filter_map(|s| s.beside.as_ref()) { l.set_visible(!yes && !l.label().is_empty()) }
}

/// The key that was pressed, named as in the file.  Shift does not change
/// the name: what the key types without it counts.
fn pressed(key: gdk::Key, code: u32, group: i32, held: gdk::ModifierType) -> Option<Key> {
    use gdk::ModifierType as M;
    let types = |k: gdk::Key| k.to_unicode().is_some_and(|c| !c.is_control());
    let plain = gdk::Display::default().and_then(|d| d.translate_key(code, M::empty(), group)).map_or(key, |(k, ..)| k);
    let plain = if types(key) && types(plain) { plain } else { key };
    let name = match plain {
        gdk::Key::Return | gdk::Key::KP_Enter => "enter".into(),
        gdk::Key::ISO_Left_Tab => "tab".into(),
        gdk::Key::Page_Up | gdk::Key::KP_Page_Up => "pageup".into(),
        gdk::Key::Page_Down | gdk::Key::KP_Page_Down => "pagedown".into(),
        gdk::Key::space => "space".into(),
        other => match other.to_unicode().filter(|c| !c.is_control()) {
            Some(c) => c.to_lowercase().to_string(),
            None => other.name()?.to_lowercase(),
        },
    };
    Some(Key { ctrl: held.contains(M::CONTROL_MASK), alt: held.contains(M::ALT_MASK), shift: held.contains(M::SHIFT_MASK), cmd: held.contains(M::SUPER_MASK), name })
}

/// Have the keys do what the file says, and follow the file when it changes.
pub fn listen(ui: &Rc<Ui>) {
    load(ui);
    let on = gtk::EventControllerKey::new();
    on.set_propagation_phase(gtk::PropagationPhase::Capture);
    let u = ui.clone();
    on.connect_key_pressed(move |on, key, code, held| {
        use glib::Propagation::{Proceed, Stop};
        // Ctrl or Shift on its way down is not the second key of two.
        if on.current_event().and_then(|e| e.downcast::<gdk::KeyEvent>().ok()).is_some_and(|e| e.is_modifier()) { return Proceed }
        // While something is asked, the keys belong to the question.
        if u.win.visible_dialog().is_some() { return Proceed }
        let Some(key) = pressed(key, code, on.group() as i32, held) else { return Proceed };
        let press = u.keys.map.borrow_mut().press(&key);
        match press {
            Press::Run(id) if action(&u, id).is_some_and(|a| a.is_enabled()) => { run(&u, id); Stop }
            Press::Wait | Press::Broken => Stop,
            Press::Run(_) | Press::Nothing => Proceed,
        }
    });
    ui.win.add_controller(on);
    let changed = |ui: &Ui| -> Option<SystemTime> { std::fs::metadata(file(ui)).and_then(|m| m.modified()).ok() };
    let (u, mut seen) = (ui.clone(), changed(ui));
    glib::timeout_add_seconds_local(2, move || {
        if u.win.application().is_none() { return glib::ControlFlow::Break }
        let now = changed(&u);
        if now != seen { seen = now; load(&u) }
        glib::ControlFlow::Continue
    });
}

/// Open the file with the keys in the text editor; the first time it explains itself.
pub fn edit_keys(ui: &Rc<Ui>) {
    let path = file(ui);
    if let Err(e) = keys::make_file(&path) { ui.say(&fill("The file for your shortcuts could not be made: {}", &[&e])); return }
    let u = ui.clone();
    gtk::FileLauncher::new(Some(&gio::File::for_path(&path))).launch(Some(&ui.win), gio::Cancellable::NONE, move |opened| if opened.is_err() { u.say(&fill("Your shortcuts are in {}", &[&file(&u).display()])) });
}

/// What the list is opened for.
#[derive(Clone, Copy, PartialEq)]
pub enum Find { All, Items, Speakers }
/// One line of the list, how well it fits, and what it does: an action, or something to ask of the station.
struct Line { fits: u32, title: String, aside: String, does: Does }
#[derive(Clone)]
enum Does { Run(&'static str), Ask(Value) }

/// What fits `typed`, best first.  The items and the people come with the actions once something is typed.
fn lines(ui: &Ui, what: Find, typed: &str) -> Vec<Line> {
    let state = ui.now.borrow();
    let as_typed = typed.split_whitespace().collect::<Vec<_>>().join(" ");
    let typed = typed.trim().to_lowercase();
    let wants = |id: &str, only: Find| keys::can(id, &state) && (what == only || what == Find::All && !typed.is_empty());
    let mut all = Vec::new();
    if what == Find::All {
        let map = ui.keys.map.borrow();
        all.extend(keys::find(&typed).into_iter().filter(|(_, a)| action(ui, a.id).is_some_and(|x| x.is_enabled())).map(|(fits, a)| Line { fits, title: t(a.title), aside: map.shown(a.id), does: Does::Run(a.id) }));
    }
    let mut add = |title: String, aside: String, does: Value| if let Some(fits) = keys::fit(&typed, &title) { all.push(Line { fits, title, aside, does: Does::Ask(does) }) };
    if wants("item", Find::Items) {
        let on = state["meeting"]["item"].as_u64();
        for (i, x) in (1..).zip(state["meeting"]["agenda"].as_array().into_iter().flatten()) {
            add(x["title"].as_str().unwrap_or_default().into(), if on == Some(i) { t("Now") } else if what == Find::All { t("Agenda") } else { String::new() }, json!({"cmd": "item", "to": i}));
        }
    }
    if wants("speaker", Find::Speakers) {
        for x in state["seats"].as_array().into_iter().flatten() {
            add(crate::meeting::person(x), if state["speaking"].is_string() && state["speaking"] == x["mic"] { t("Now") } else if what == Find::All { t("Speaking") } else { String::new() }, json!({"cmd": "speaker", "mic": x["mic"]}));
        }
        if what == Find::Speakers { add(t("Nobody chosen"), String::new(), json!({"cmd": "speaker", "mic": ""})) }
    }
    all.sort_by_key(|l| l.fits);
    // Somebody who has no seat, last.
    if what == Find::Speakers && as_typed.chars().count() > 1 && !all.iter().any(|l| l.title.to_lowercase() == typed) {
        all.push(Line { fits: 0, title: fill("{}, who has no seat", &[&as_typed]), aside: t("As typed"), does: Does::Ask(json!({"cmd": "speaker", "name": as_typed})) });
    }
    all
}

/// Everything that can be done now, found by typing.
pub fn palette(ui: &Rc<Ui>, what: Find) {
    let asks = t(match what { Find::All => "What do you want to do?", Find::Items => "Which item?", Find::Speakers => "Who is speaking?" });
    let entry = gtk::SearchEntry::builder().placeholder_text(&asks).hexpand(true).margin_top(12).margin_start(12).margin_end(12).build();
    entry.set_search_delay(0);
    let list = gtk::ListBox::builder().selection_mode(gtk::SelectionMode::Browse).build();
    let scroll = gtk::ScrolledWindow::builder().child(&list).vexpand(true).hscrollbar_policy(gtk::PolicyType::Never).margin_bottom(8).build();
    let body = column(6);
    body.append(&entry); body.append(&scroll);
    let dialog = adw::Dialog::builder().title(&asks).content_width(600).content_height(460).child(&body).focus_widget(&entry).css_classes(["find"]).build();

    let found: Rc<RefCell<Vec<Does>>> = Rc::default();
    let show = {
        let (ui, list, found) = (ui.clone(), list.clone(), found.clone());
        move |typed: &str| {
            let all = lines(&ui, what, typed);
            list.remove_all();
            list.set_placeholder(Some(&gtk::Label::builder().label(t("Nothing by that name. Try another word.")).css_classes(["dim-label"]).margin_top(24).build()));
            for l in &all {
                let r = row(12);
                r.append(&gtk::Label::builder().label(&l.title).xalign(0.0).hexpand(true).ellipsize(EllipsizeMode::End).build());
                r.append(&gtk::Label::builder().label(&l.aside).css_classes(["key"]).build());
                list.append(&r);
            }
            // Choosing an item is mostly to go on: the one after this is ready.
            let at = if what == Find::Items && typed.is_empty() { ui.now.borrow()["meeting"]["item"].as_i64().unwrap_or(0).min(all.len() as i64 - 1) as i32 } else { 0 };
            list.select_row(list.row_at_index(at).as_ref());
            found.replace(all.into_iter().map(|l| l.does).collect());
        }
    };
    show("");
    entry.connect_search_changed(move |e| show(&e.text()));

    let pick = {
        let (ui, list, dialog) = (ui.clone(), list.clone(), dialog.clone());
        move || {
            let Some(does) = list.selected_row().and_then(|r| found.borrow().get(r.index() as usize).cloned()) else { return };
            dialog.close();
            match does { Does::Run(id) => run(&ui, id), Does::Ask(what) => ui.ask(what) }
        }
    };
    let p = pick.clone();
    entry.connect_activate(move |_| p());
    list.connect_row_activated(move |_, _| pick());
    let arrows = gtk::EventControllerKey::new();
    arrows.set_propagation_phase(gtk::PropagationPhase::Capture);
    let d = dialog.clone();
    arrows.connect_key_pressed(move |_, key, _, _| {
        let step = match key { gdk::Key::Down => 1, gdk::Key::Up => -1, gdk::Key::Escape => { d.close(); return glib::Propagation::Stop } _ => return glib::Propagation::Proceed };
        let at = list.selected_row().map_or(0, |r| r.index());
        if let Some(row) = list.row_at_index((at + step).max(0)) {
            list.select_row(Some(&row));
            // Typing goes on in the entry, so the list is moved along by hand.
            if let Some(place) = row.compute_bounds(&list) { scroll.vadjustment().clamp_page(place.y().into(), (place.y() + place.height()).into()) }
        }
        glib::Propagation::Stop
    });
    dialog.add_controller(arrows);
    dialog.present(Some(&ui.win));
}
