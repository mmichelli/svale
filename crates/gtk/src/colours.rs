//! The colours of the window: Svale's own, as on the public's pages, or the
//! computer's.  On Omarchy the computer's are those of its current theme, and
//! change with it; elsewhere they are the desktop's, which libadwaita follows
//! by itself.  What says how the room stands keeps its colours in every theme.
use adw::prelude::*;
use gtk::{gio, glib};
use std::{cell::Cell, path::PathBuf};
use svale_core::colour::{contrast, light, rgb};

/// `#rrggbb` each, and nothing else, as they are written into the styles.
#[derive(Debug, Clone, PartialEq)]
struct Palette { ground: String, page: String, raised: String, ink: String, accent: String, on_accent: String }

impl Palette {
    /// The colours of the public's pages (docs/design-system.md).
    fn svale(dark: bool) -> Self {
        let [ground, page, raised, ink, accent, on_accent] = if dark {
            ["#111827", "#1C2739", "#28354A", "#EEF3F9", "#A9C1F0", "#111827"]
        } else {
            ["#E1EBF4", "#FFFFFF", "#FFFFFF", "#131C2B", "#1F4DA1", "#FFFFFF"]
        }.map(String::from);
        Palette { ground, page, raised, ink, accent, on_accent }
    }
    /// From an Omarchy theme's colors.toml.  None when one that is needed is missing, or is not a colour.
    fn omarchy(toml: &str) -> Option<Self> {
        let colour = |key: &str| toml.lines().filter_map(|l| l.split_once('=')).find(|(k, _)| k.trim() == key).map(|(_, v)| v.trim().trim_matches('"').to_string()).filter(|v| rgb(v).is_some());
        let (ground, ink, accent) = (colour("background")?, colour("foreground")?, colour("accent")?);
        let raised = colour("lighter_background").unwrap_or_else(|| ground.clone());
        let on = |c: &str| contrast(rgb(c).unwrap_or_default(), rgb(&accent).unwrap_or_default());
        let on_accent = if on(&ground) > on(&ink) { &ground } else { &ink }.clone();
        Some(Palette { page: raised.clone(), ground, raised, ink, accent, on_accent })
    }
    fn dark(&self) -> bool { rgb(&self.ground).map(light) < rgb(&self.ink).map(light) }
    /// With `variables`, also for a GTK that knows CSS variables.
    fn css(&self, variables: bool) -> String {
        let Palette { ground, page, raised, ink, accent, on_accent } = self;
        let named = [
            ("window-bg", ground), ("window-fg", ink), ("view-bg", page), ("view-fg", ink), ("headerbar-bg", ground), ("headerbar-fg", ink), ("headerbar-backdrop", ground),
            ("card-bg", page), ("card-fg", ink), ("popover-bg", raised), ("popover-fg", ink), ("dialog-bg", ground), ("dialog-fg", ink), ("accent-bg", accent), ("accent-fg", on_accent), ("accent", accent),
        ];
        let older: String = named.iter().map(|(name, c)| format!("@define-color {}_color {c};\n", name.replace('-', "_"))).collect();
        if !variables { return older }
        // libadwaita reads the variables from 1.6 on.
        let newer: String = named.iter().map(|(name, c)| format!("--{name}-color: {c}; ")).collect();
        format!("{older}:root {{ {newer}}}\n")
    }
}

fn variables_known() -> bool { (gtk::major_version(), gtk::minor_version()) >= (4, 16) }
/// Where Omarchy keeps what is current, on a computer that has it.
fn omarchy() -> Option<PathBuf> { Some(glib::home_dir().join(".local/state/omarchy/current")).filter(|d| d.join("theme/colors.toml").exists()) }

thread_local! {
    static WORN: gtk::CssProvider = gtk::CssProvider::new();
    static COMPUTERS: Cell<bool> = const { Cell::new(false) };
}

/// Wear Svale's own colours, or the computer's, from now on.
pub fn wear(computers: bool) {
    COMPUTERS.set(computers);
    let manager = adw::StyleManager::default();
    let theme = omarchy().filter(|_| computers).and_then(|d| std::fs::read_to_string(d.join("theme/colors.toml")).ok()).and_then(|t| Palette::omarchy(&t));
    manager.set_color_scheme(match &theme {
        Some(t) if t.dark() => adw::ColorScheme::ForceDark,
        Some(_) => adw::ColorScheme::ForceLight,
        None => adw::ColorScheme::Default,
    });
    let palette = theme.or_else(|| (!computers).then(|| Palette::svale(manager.is_dark())));
    WORN.with(|w| w.load_from_string(&palette.map(|p| p.css(variables_known())).unwrap_or_default()));
}

/// Wear the colours from the start, and change when the computer does.
pub fn follow(display: &gtk::gdk::Display, computers: bool) {
    WORN.with(|w| gtk::style_context_add_provider_for_display(display, w, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION));
    wear(computers);
    adw::StyleManager::default().connect_dark_notify(|_| wear(COMPUTERS.get()));
    let Some(Ok(monitor)) = omarchy().map(|d| gio::File::for_path(d).monitor_directory(gio::FileMonitorFlags::WATCH_MOVES, gio::Cancellable::NONE)) else { return };
    monitor.connect_changed(|_, _, _, _| wear(COMPUTERS.get()));
    // It watches for as long as the window runs.
    std::mem::forget(monitor);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_theme_of_the_computer_is_worn() {
        let nord = "accent = \"#81a1c1\"\nbackground = \"#2e3440\"\nlighter_background = \"#3b4252\"\nforeground = \"#d8dee9\"\n";
        let p = Palette::omarchy(nord).unwrap();
        assert!(p.dark() && p.css(true).contains("--window-bg-color: #2e3440;") && !p.css(false).contains("--"));
        assert_eq!(Palette::omarchy(""), None);
        assert_eq!(Palette::omarchy(&nord.replace("#81a1c1", "#81a1c1; } * { opacity: 0")), None);
    }

    #[test]
    fn our_own_colours_can_be_read() {
        let seen = |a: &str, b: &str| contrast(rgb(a).unwrap(), rgb(b).unwrap());
        for dark in [false, true] {
            let p = Palette::svale(dark);
            assert_eq!(p.dark(), dark);
            for (text, on) in [(&p.ink, &p.ground), (&p.ink, &p.page), (&p.ink, &p.raised), (&p.on_accent, &p.accent), (&p.accent, &p.ground), (&p.accent, &p.raised)] { assert!(seen(text, on) >= 4.5, "{text} on {on}") }
            // White on nearly white gets lost.
            assert!(seen(&p.page, &p.ground) >= 1.15, "{} on {}", p.page, p.ground);
        }
    }
}
