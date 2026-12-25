//! The words people read, for every window: Norwegian Bokmål, or English.
//! The English text is the key, so a text nobody has translated is shown in
//! English and never missing.  What the station and its helpers say is found
//! here too, with whatever stands in the places marked `{}`.
use std::{collections::BTreeMap, fmt::Display, sync::{atomic::{AtomicBool, Ordering}, LazyLock}};

static NB: LazyLock<BTreeMap<String, String>> = LazyLock::new(|| serde_json::from_str(include_str!("nb.json")).expect("nb.json reads"));
static ENGLISH: AtomicBool = AtomicBool::new(false);

pub fn speak_english(yes: bool) { ENGLISH.store(yes, Ordering::Relaxed) }
pub fn english() -> bool { ENGLISH.load(Ordering::Relaxed) }

/// `text` in the chosen language.
pub fn t(text: &str) -> String { if english() { text.into() } else { nb(text) } }
/// The same, with each `{}` replaced by the next value.
pub fn fill(text: &str, with: &[&dyn Display]) -> String { put(&t(text), &with.iter().map(|w| w.to_string()).collect::<Vec<_>>()) }

fn put(text: &str, with: &[String]) -> String {
    let mut parts = text.split("{}");
    let mut out = parts.next().unwrap_or_default().to_string();
    for (i, p) in parts.enumerate() { out += with.get(i).map_or("", |w| w); out += p }
    out
}

fn nb(text: &str) -> String {
    if let Some(s) = NB.get(text) { return s.clone() }
    // Something the station made, such as "eva: Two cameras have this id.": the longest fitting pattern.
    let found = NB.iter().filter(|(k, _)| k.contains("{}")).filter_map(|(k, v)| Some((k.len(), v, holes(k, text)?))).max_by_key(|(n, ..)| *n);
    found.map_or_else(|| text.into(), |(_, v, held)| put(v, &held.iter().map(|h| nb(h)).collect::<Vec<_>>()))
}

/// What stands in the places of `pattern`, if `text` is made from it.
fn holes(pattern: &str, text: &str) -> Option<Vec<String>> {
    let parts: Vec<&str> = pattern.split("{}").collect();
    let (first, last) = (parts.first()?, parts.last()?);
    // A pattern of holes alone would fit anything.
    if parts.iter().map(|p| p.trim().len()).sum::<usize>() < 4 { return None }
    let mut rest = text.strip_prefix(first)?;
    let mut held = Vec::new();
    for p in &parts[1..parts.len() - 1] { let (before, after) = rest.split_once(p)?; held.push(before.to_string()); rest = after }
    held.push(rest.strip_suffix(last)?.to_string());
    held.iter().all(|h| !h.is_empty()).then_some(held)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_the_station_says_is_understood() {
        assert_eq!(nb("There is no item 9. The last is 3."), "Det finnes ikke noe punkt 9. Det siste er 3.");
        assert_eq!(nb("A meeting that is ended can't go to on air."), "Et møte som er avsluttet, kan ikke bli direkte.");
        assert_eq!(nb("Nobody has translated this."), "Nobody has translated this.");
        assert_eq!(put("{} av {}", &["{}".into(), "2".into()]), "{} av 2");
    }

    #[test]
    fn a_translation_has_the_same_places() {
        for (k, v) in NB.iter() { assert_eq!(k.matches("{}").count(), v.matches("{}").count(), "{k}"); assert!(!v.contains("{}{}"), "{k}") }
    }

    /// Every sentence the station can show a person, and every one in the window, has its translation.
    #[test]
    fn nothing_is_left_in_english() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let mut missing = Vec::new();
        for f in ["service/src/station.rs", "service/src/uplink.rs", "service/src/visca.rs", "service/src/store.rs", "core/src/meeting.rs", "core/src/profile.rs", "core/src/agenda.rs"] {
            for s in strings(&std::fs::read_to_string(root.join(f)).unwrap()) {
                if s.starts_with(|c: char| c.is_ascii_uppercase() || c == '{') && s.ends_with(['.', '"']) && s.contains(' ') && s.len() > 12 && !NB.contains_key(&s) { missing.push(format!("{f}: {s}")) }
            }
        }
        for a in crate::keys::ACTIONS { if !NB.contains_key(a.title) { missing.push(format!("keys.rs: {}", a.title)) } }
        for e in std::fs::read_dir(root.join("gtk/src")).unwrap().flatten() {
            let text = std::fs::read_to_string(e.path()).unwrap();
            for call in [" t(\"", "(t(\"", "&t(\"", "fill(\"", "!t(\""] {
                for part in text.split(call).skip(1) { let s = strings(&format!("\"{part}")).into_iter().next().unwrap_or_default(); if !NB.contains_key(&s) { missing.push(format!("{}: {s}", e.file_name().display())) } }
            }
        }
        assert!(missing.is_empty(), "{}", missing.join("\n"));
    }

    /// The string literals of a source file, before its tests, with every place written `{}`.
    fn strings(source: &str) -> Vec<String> {
        let mut all = Vec::new();
        for line in source.split("#[cfg(test)]").next().unwrap_or_default().lines().filter(|l| !l.trim_start().starts_with("//")) {
            let (mut c, mut now) = (line.chars(), None::<String>);
            while let Some(x) = c.next() {
                match (&mut now, x) {
                    (Some(s), '\\') => s.extend(c.next()),
                    (Some(_), '"') => all.extend(now.take()),
                    (Some(s), '{') => { s.push('{'); for y in c.by_ref() { if y == '}' { break } } s.push('}') }
                    (Some(s), x) => s.push(x),
                    (None, '\'') => { let mut two = c.clone(); if two.next() == Some('"') && two.next() == Some('\'') { c = two } }
                    (None, '"') => now = Some(String::new()),
                    _ => {}
                }
            }
        }
        all
    }
}
