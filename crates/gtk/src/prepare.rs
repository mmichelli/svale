//! Between meetings: name the next one, paste its agenda, and see whether
//! everything is ready.
use crate::{column, commands, empty, label, row, Ui};
use adw::prelude::*;
use gtk::glib;
use serde_json::{json, Value};
use std::{cell::Cell, rc::Rc};
use svale_core::words::{fill, t};

pub struct Page { pub root: gtk::Box, ui: Rc<Ui>, before: gtk::Label, checks: gtk::Box, verdict: gtk::Label, asked: Cell<bool>, title: gtk::Entry, known: Cell<bool>, go: commands::Button, setup: commands::Button }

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
        let title = gtk::Entry::builder().text(t("Council")).css_classes(["title-entry"]).activates_default(true).build();
        let (scroll, agenda) = editor(260);
        let before = label("");
        let form = column(8);
        let named = label(&t("Name")); named.set_mnemonic_widget(Some(&title));
        let listed = label(&t("Agenda, one item on each line")); listed.set_mnemonic_widget(Some(&agenda)); listed.set_margin_top(10);
        let (word_scroll, words) = editor(110);
        let word_box = column(6); let how = label(&t(crate::setup::HOW)); how.add_css_class("dim-label"); word_box.append(&how); word_box.append(&word_scroll);
        words.update_property(&[gtk::accessible::Property::Label(&t("Words in this meeting"))]);
        let more = gtk::Expander::builder().label(t("Words in this meeting")).child(&word_box).margin_top(6).build();
        let heading = label(&t("Next meeting")); heading.add_css_class("title-1");
        let calm = label(&t("Nothing is sent until you start the broadcast.")); calm.add_css_class("dim-label");
        for w in [heading.upcast_ref::<gtk::Widget>(), named.upcast_ref(), title.upcast_ref(), listed.upcast_ref(), scroll.upcast_ref(), more.upcast_ref(), calm.upcast_ref(), before.upcast_ref()] { form.append(w) }
        form.set_hexpand(true);

        let (checks, verdict) = (column(10), label(""));
        verdict.add_css_class("title-3");
        let again = commands::button(ui, "check", &t("Check again"), &["pill"]).button;
        again.set_halign(gtk::Align::Start);
        let side = column(12);
        for w in [verdict.upcast_ref::<gtk::Widget>(), checks.upcast_ref(), again.upcast_ref()] { side.append(w) }
        side.set_size_request(380, -1);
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

        let me = Rc::new(Page { root, ui: ui.clone(), before, checks, verdict, asked: Cell::new(false), title: title.clone(), known: Cell::new(false), go, setup });
        let (my, name) = (me.clone(), title);
        commands::on(ui, "new", move |u| {
            // Once, however many times it is pressed.
            commands::enable(u, "new", false);
            let (u, a, w, my) = (u.clone(), agenda.clone(), words.clone(), my.clone());
            u.clone().station.ask(json!({"cmd": "new", "title": name.text().as_str(), "agenda": items(&agenda), "words": items(&words)}), move |r| {
                match r { Ok(_) => { a.buffer().set_text(""); w.buffer().set_text(""); my.asked.set(false) } Err(e) => { commands::offer(&u, &u.now.borrow()); u.say(&e) } }
            });
        });
        commands::on(ui, "practise", |u| u.ask(json!({"cmd": "new", "title": t("Practice"), "practice": true, "agenda": [t("The first item"), t("The second item"), t("The third item")]})));
        let my = me.clone();
        commands::on(ui, "check", move |_| my.check());
        me
    }

    pub fn show(self: &Rc<Self>, s: &Value) {
        if !self.asked.replace(true) { self.check(); self.title.grab_focus(); }
        let known = s["municipality"].is_string();
        // The first time there is one thing to do.
        if known && !self.known.replace(known) { self.check() }
        self.setup.call(&t(if known { "Room and server" } else { "Set up the room" }));
        self.setup.mark("suggested-action", !known); self.setup.mark("flat", known); self.go.mark("suggested-action", known);
        let left = s["to_send"].as_u64().unwrap_or(0);
        self.before.set_label(&if !s["meeting"].is_object() || !s["server"]["url"].is_string() { String::new() } else if left > 0 { fill("{} recordings are on their way to the server.", &[&left]) } else { t("The last meeting is safe on the server.") });
    }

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
                my.verdict.set_label(&if wrong == 0 { t("Everything is ready.") } else { fill("{} to put right before the meeting", &[&wrong]) });
                for c in &all {
                    let ok = c["ok"] == true;
                    let r = row(10);
                    let icon = gtk::Image::builder().icon_name(if ok { "object-select-symbolic" } else { "dialog-warning-symbolic" }).valign(gtk::Align::Start).margin_top(3).build();
                    icon.add_css_class(if ok { "success" } else { "error" });
                    let words = column(2);
                    let what = label(&t(c["what"].as_str().unwrap_or_default()));
                    if !ok { what.add_css_class("heading") }
                    words.append(&what);
                    if !ok { let fix = label(&c["fix"].as_str().unwrap_or_default().lines().map(t).collect::<Vec<_>>().join("\n")); fix.set_selectable(true); fix.set_max_width_chars(44); words.append(&fix) }
                    r.append(&icon); r.append(&words);
                    my.checks.append(&r);
                }
            });
        });
    }
}
