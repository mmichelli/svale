//! The clerk's window on Linux.  It shows what the station says and passes on
//! what the clerk presses; it decides nothing, and closing it stops nothing.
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

fn build(app: &adw::Application, dir: PathBuf) {
    let win = adw::ApplicationWindow::builder().application(app).title("Svale").default_width(1280).default_height(800).width_request(720).height_request(520).build();
    let (toasts, stack) = (adw::ToastOverlay::new(), gtk::Stack::builder().transition_type(gtk::StackTransitionType::None).build());
    // The page is made once there is a station to ask, and hears it through here.
    type Hear = Box<dyn Fn(Result<Value, String>)>;
    let hear: Rc<RefCell<Option<Hear>>> = Rc::default();
    let h = hear.clone();
    let station = station::Station::open(dir.clone(), move |v| if let Some(f) = &*h.borrow() { f(v) });
    let ui = Rc::new(Ui { win: win.clone(), toasts: toasts.clone(), station, dir, now: RefCell::default() });

    let wait = adw::StatusPage::builder().title(t("Connecting to Svale")).build();
    let (meeting, prepare) = (meeting::Page::new(&ui), prepare::Page::new(&ui));
    stack.add_named(&wait, Some("wait"));
    stack.add_named(&prepare.root, Some("prepare"));
    stack.add_named(&meeting.root, Some("meeting"));

    let title = adw::WindowTitle::new("Svale", "");
    let menu = gio::Menu::new();
    menu.append(Some(&t("Room and server")), Some("win.setup::room"));
    let act = gio::SimpleAction::new("setup", Some(glib::VariantTy::STRING));
    let u = ui.clone();
    act.connect_activate(move |_, at| setup::open(&u, at.and_then(|v| v.str()).unwrap_or("room")));
    win.add_action(&act);
    menu.append(Some(if words::english() { "Norsk" } else { "English" }), Some("app.language"));
    let bar = adw::HeaderBar::builder().title_widget(&title).build();
    bar.pack_end(&gtk::MenuButton::builder().icon_name("open-menu-symbolic").menu_model(&menu).primary(true).build());
    let view = adw::ToolbarView::builder().content(&stack).build();
    view.add_top_bar(&bar);
    toasts.set_child(Some(&view));
    win.set_content(Some(&toasts));

    hear.replace(Some(Box::new(move |v| match v {
        Err(why) => { if !why.is_empty() { wait.set_description(Some(&fill("Svale does not start: {}", &[&why]))) } stack.set_visible_child_name("wait") }
        Ok(v) => {
            if let Some(p) = v["preview"].as_str() { meeting.picture(p) }
            if v["level"].is_object() { meeting.level(&v["level"]) }
            let s = &v["state"];
            if !s.is_object() { return }
            let first = ui.now.replace(s.clone()).is_null();
            let under_way = s["meeting"].is_object() && s["meeting"]["wanted"] != "ended";
            title.set_title(s["meeting"]["title"].as_str().filter(|_| under_way).unwrap_or("Svale"));
            title.set_subtitle(s["municipality"].as_str().unwrap_or_default());
            if under_way { meeting.show(s) } else { prepare.show(s) }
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
    app.connect_startup(|_| {
        let css = gtk::CssProvider::new();
        css.load_from_string(include_str!("style.css"));
        if let Some(d) = gdk::Display::default() { gtk::style_context_add_provider_for_display(&d, &css, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION) }
    });
    let language = gio::SimpleAction::new("language", None);
    let (d, a) = (dir.clone(), app.clone());
    language.connect_activate(move |_, _| {
        words::speak_english(!words::english());
        let _ = std::fs::write(d.join("window.json"), json!({"english": words::english()}).to_string());
        // Every text is made anew.
        let old = a.active_window();
        build(&a, d.clone());
        if let Some(w) = old { w.destroy() }
    });
    app.add_action(&language);
    app.connect_activate(move |a| if let Some(w) = a.active_window() { w.present() } else { build(a, dir.clone()) });
    app.run_with_args::<&str>(&[])
}
