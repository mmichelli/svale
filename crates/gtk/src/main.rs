//! The clerk's window on Linux.  It shows what the station says and passes on
//! what the clerk presses; it decides nothing, and closing it stops nothing.
mod colours;
mod commands;
mod meeting;
mod prepare;
mod setup;
mod station;

use adw::prelude::*;
use gtk::{gdk, gio, glib};
use serde_json::{json, Value};
use std::{cell::RefCell, path::PathBuf, rc::Rc};
use svale_core::words::{self, fill, t};

pub struct Ui {
    pub win: adw::ApplicationWindow,
    pub toasts: adw::ToastOverlay,
    pub station: Rc<station::Station>,
    pub dir: PathBuf,
    /// What the station last said.
    pub now: RefCell<Value>,
    pub keys: commands::Keys,
}
impl Ui {
    pub fn say(&self, text: &str) { self.toasts.add_toast(adw::Toast::builder().title(glib::markup_escape_text(text)).timeout(6).build()) }
    /// Ask, and tell the clerk if it is refused.
    pub fn ask(self: &Rc<Self>, what: Value) { let me = self.clone(); self.station.ask(what, move |r| if let Err(e) = r { me.say(&e) }) }
}

pub fn label(text: &str) -> gtk::Label { gtk::Label::builder().label(text).xalign(0.0).wrap(true).wrap_mode(gtk::pango::WrapMode::WordChar).build() }
pub fn column(gap: i32) -> gtk::Box { gtk::Box::new(gtk::Orientation::Vertical, gap) }
pub fn row(gap: i32) -> gtk::Box { gtk::Box::new(gtk::Orientation::Horizontal, gap) }
pub fn empty(b: &impl IsA<gtk::Widget>) { while let Some(c) = b.first_child() { c.unparent() } }

/// What follows a word on the command line.
fn after(word: &str) -> Option<String> { std::env::args().skip_while(|a| a != word).nth(1) }
fn data() -> PathBuf { after("--data").map_or_else(|| glib::user_data_dir().join("svale"), PathBuf::from) }
fn kept(dir: &std::path::Path) -> Value { std::fs::read(dir.join("window.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or(json!({})) }

/// Keep one of the window's own settings.
fn keep(dir: &std::path::Path, name: &str, value: Value) { let mut all = kept(dir); all[name] = value; let _ = std::fs::write(dir.join("window.json"), all.to_string()); }

const LARGER: f64 = 1.1;
/// The size of the text against the computer's own, kept in per cent.
fn text_size(dir: &std::path::Path) -> f64 { (kept(dir)["text"].as_f64().unwrap_or(100.0) / 100.0).clamp(0.8, 2.0) }
fn wear_size(dir: &std::path::Path) {
    thread_local!(static OWN: std::cell::Cell<i32> = const { std::cell::Cell::new(0) });
    let Some(s) = gtk::Settings::default() else { return };
    if OWN.get() == 0 { OWN.set(if s.gtk_xft_dpi() > 0 { s.gtk_xft_dpi() } else { 96 * 1024 }) }
    s.set_gtk_xft_dpi((f64::from(OWN.get()) * text_size(dir)) as i32);
}

/// What every page can be asked for.  The rest is told by the pages themselves.
fn everywhere(ui: &Rc<Ui>) {
    use commands::{on, palette, Find};
    on(ui, "palette", |u| palette(u, Find::All));
    for (id, at) in [("setup", "room"), ("setup-seats", "seats"), ("setup-words", "words"), ("setup-server", "server")] { on(ui, id, move |u| setup::open(u, at)) }
    on(ui, "colours", |u| { let computers = kept(&u.dir)["colours"] != "computer"; keep(&u.dir, "colours", if computers { "computer" } else { "svale" }.into()); colours::wear(computers) });
    for (id, by) in [("bigger", LARGER), ("smaller", 1.0 / LARGER)] { on(ui, id, move |u| { keep(&u.dir, "text", ((text_size(&u.dir) * by).clamp(0.8, 2.0) * 100.0).round().into()); wear_size(&u.dir) }) }
    on(ui, "keymap", commands::edit_keys);
    on(ui, "quit", |u| u.win.close());
    on(ui, "language", |u| if let Some(a) = u.win.application() { a.activate_action("language", None) });
}

fn build(app: &adw::Application, dir: PathBuf) {
    let win = adw::ApplicationWindow::builder().application(app).title("Svale").default_width(1280).default_height(800).width_request(640).height_request(600).build();
    win.add_css_class("svale");
    let (toasts, stack) = (adw::ToastOverlay::new(), gtk::Stack::builder().vhomogeneous(false).transition_type(gtk::StackTransitionType::None).build());
    // The page is made once there is a station to ask, and hears it through here.
    type Hear = Box<dyn Fn(Result<Value, String>)>;
    let hear: Rc<RefCell<Option<Hear>>> = Rc::default();
    let h = hear.clone();
    let station = station::Station::open(dir.clone(), move |v| if let Some(f) = &*h.borrow() { f(v) });
    let ui = Rc::new(Ui { win: win.clone(), toasts: toasts.clone(), station, dir, now: RefCell::default(), keys: commands::Keys::default() });

    let wait = adw::StatusPage::builder().title(t("Connecting to Svale")).build();
    let (meeting, prepare) = (meeting::Page::new(&ui), prepare::Page::new(&ui));
    stack.add_named(&wait, Some("wait"));
    stack.add_named(&prepare.root, Some("prepare"));
    stack.add_named(&meeting.root, Some("meeting"));

    commands::listen(&ui);

    let title = adw::WindowTitle::new("Svale", "");
    everywhere(&ui);
    let menu = gio::Menu::new();
    let part = |all: &[(&str, &str)]| { let m = gio::Menu::new(); for (name, id) in all { m.append(Some(name), Some(&format!("win.{id}"))) } menu.append_section(None, &m) };
    part(&[(&t("Show all commands"), "palette"), (&t("Room and server"), "setup")]);
    part(&[(&t("Larger text"), "bigger"), (&t("Smaller text"), "smaller"), (&t("Use the computer's colours, or Svale's own"), "colours"), (if words::english() { "Norsk" } else { "English" }, "language")]);
    part(&[(&t("Change the shortcuts"), "keymap")]);
    let bar = adw::HeaderBar::builder().title_widget(&title).build();
    bar.pack_end(&gtk::MenuButton::builder().icon_name("open-menu-symbolic").menu_model(&menu).primary(true).build());
    let view = adw::ToolbarView::builder().content(&stack).build();
    view.add_top_bar(&bar);
    toasts.set_child(Some(&view));
    win.set_content(Some(&toasts));
    if let Ok(narrow) = adw::BreakpointCondition::parse("max-width: 1150px") {
        let b = adw::Breakpoint::new(narrow);
        let (u, u2) = (ui.clone(), ui.clone());
        b.connect_apply(move |_| commands::narrow(&u, true));
        b.connect_unapply(move |_| commands::narrow(&u2, false));
        win.add_breakpoint(b);
    }
    // Half a screen, beside the minutes.  Of two that fit, the last one counts, so it does the work of both.
    if let Ok(small) = adw::BreakpointCondition::parse("max-width: 960px") {
        let b = adw::Breakpoint::new(small);
        let set = { let (u, m, p) = (ui.clone(), meeting.clone(), prepare.clone()); move |yes| { commands::narrow(&u, yes); m.small(yes); p.small(yes) } };
        let back = set.clone();
        b.connect_apply(move |_| set(true));
        b.connect_unapply(move |_| back(false));
        win.add_breakpoint(b);
    }

    hear.replace(Some(Box::new(move |v| match v {
        Err(why) => { if !why.is_empty() { wait.set_description(Some(&fill("Svale does not start: {}", &[&why]))) } stack.set_visible_child_name("wait") }
        Ok(v) => {
            if let Some(p) = v["preview"].as_str() { meeting.picture(p) }
            if v["level"].is_object() { meeting.level(&v["level"]) }
            let s = &v["state"];
            if !s.is_object() { return }
            commands::offer(&ui, s);
            let first = ui.now.replace(s.clone()).is_null();
            let under_way = s["meeting"].is_object() && s["meeting"]["wanted"] != "ended";
            title.set_title(s["meeting"]["title"].as_str().filter(|_| under_way).unwrap_or("Svale"));
            title.set_subtitle(s["municipality"].as_str().unwrap_or_default());
            if under_way { prepare.waits(s); meeting.show(s) } else { prepare.show(s) }
            stack.set_visible_child_name(if under_way { "meeting" } else { "prepare" });
            // `--setup room` opens it at once, for whoever installs Svale.
            if let Some(at) = after("--setup").filter(|_| first) { setup::open(&ui, &at) }
        }
    })));
    win.present();
}

fn main() -> glib::ExitCode {
    let dir = data();
    words::speak_english(kept(&dir)["english"] == true);
    let id = std::env::var("SVALE_APP_ID").unwrap_or("no.swiftner.Svale".into());
    let app = adw::Application::builder().application_id(id).build();
    let d = dir.clone();
    app.connect_startup(move |_| {
        let css = gtk::CssProvider::new();
        css.load_from_string(include_str!("style.css"));
        if let Some(screen) = gdk::Display::default() { gtk::style_context_add_provider_for_display(&screen, &css, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION); colours::follow(&screen, kept(&d)["colours"] == "computer") }
        wear_size(&d);
    });
    let language = gio::SimpleAction::new("language", None);
    let (d, a) = (dir.clone(), app.clone());
    language.connect_activate(move |_, _| {
        words::speak_english(!words::english());
        keep(&d, "english", words::english().into());
        // Every text is made anew.
        let old = a.active_window();
        build(&a, d.clone());
        if let Some(w) = old { w.destroy() }
    });
    app.add_action(&language);
    app.connect_activate(move |a| if let Some(w) = a.active_window() { w.present() } else { build(a, dir.clone()) });
    app.run_with_args::<&str>(&[])
}

/// A time as it is said here, from milliseconds since 1970.
fn local(ms: i64) -> Option<glib::DateTime> { glib::DateTime::from_unix_local(ms / 1000).ok() }
/// How many midnights there are until then.
pub fn days_to(ms: i64) -> Option<i64> {
    let midnight = |d: glib::DateTime| glib::DateTime::from_local(d.year(), d.month(), d.day_of_month(), 0, 0, 0.0).ok().map(|d| d.to_unix());
    // A day may be an hour longer or shorter.
    Some((midnight(local(ms)?)? - midnight(glib::DateTime::now_local().ok()?)? + 12 * 3600).div_euclid(24 * 3600))
}
/// Hours and minutes.
pub fn at(ms: i64) -> String { local(ms).and_then(|d| Some(d.format("%H:%M").ok()?.into())).unwrap_or_default() }
/// Hours and minutes of a time that is today.
pub fn at_today(ms: i64) -> Option<String> { (days_to(ms) == Some(0)).then(|| at(ms)) }
/// "Today at 18:00", or "Thursday 14 January at 18:00".
pub fn when(ms: i64) -> String {
    let Some(d) = local(ms) else { return String::new() };
    let time = d.format("%H:%M").unwrap_or_default();
    match days_to(ms) {
        Some(0) => fill("Today at {}", &[&time]),
        Some(1) => fill("Tomorrow at {}", &[&time]),
        _ => fill("{} {} {} at {}", &[&t(DAYS[(d.day_of_week() as usize + 6) % 7]), &d.day_of_month(), &t(MONTHS[(d.month() as usize + 11) % 12]), &time]),
    }
}
const DAYS: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];
const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
