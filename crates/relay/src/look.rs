//! How an organisation's pages look: its own colour, logo, texts, languages
//! and links.  One colour is enough.  The others are worked out from it, so
//! that everything can be read whatever colour is chosen.
use svale_core::colour::{contrast, hex, mix, rgb, until_seen, Rgb, BLACK, WHITE};
use crate::{chamber::{may, Refuse, READ}, db::{hash, Place}, public::gone, Shared};
use axum::{body::Bytes, extract::{Path, Query, State}, http::{header, HeaderMap, StatusCode}, response::{IntoResponse, Response}, Json};
use base64::Engine;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;

pub const TEXTS: &str = include_str!("../web/texts.json");
const LOGO: usize = 500_000;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Look {
    /// `#RRGGBB`
    #[serde(skip_serializing_if = "Option::is_none")] pub colour: Option<String>,
    /// A few words at the foot of every page, by language.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")] pub about: BTreeMap<String, String>,
    /// Links at the foot, such as to the accessibility statement.
    #[serde(skip_serializing_if = "Vec::is_empty")] pub links: Vec<Link>,
    /// Other words than Svale's own, by language and by name.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")] pub texts: BTreeMap<String, BTreeMap<String, String>>,
    /// Further languages, by code, with their own names for themselves.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")] pub languages: BTreeMap<String, String>,
    /// Whether the public may suggest corrections.
    pub suggestions: bool,
    /// Styles that come after everything else.
    #[serde(skip_serializing_if = "String::is_empty")] pub css: String,
}
impl Default for Look { fn default() -> Look { Look { colour: None, about: BTreeMap::new(), links: vec![], texts: BTreeMap::new(), languages: BTreeMap::new(), suggestions: true, css: String::new() } } }
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Link { pub text: String, pub url: String }

fn texts() -> BTreeMap<String, BTreeMap<String, String>> { serde_json::from_str(TEXTS).unwrap_or_default() }

impl Look {
    fn wrong(&self) -> Option<String> {
        if self.colour.as_deref().is_some_and(|c| rgb(c).is_none()) { return Some("colour is written as #RRGGBB, such as #00663C.".into()) }
        let ours = texts();
        if let Some(l) = self.languages.keys().find(|l| ours.contains_key(*l) || !(2..=3).contains(&l.len()) || !l.bytes().all(|b| b.is_ascii_lowercase())) { return Some(format!("\"{l}\" is not a code for a further language, such as se for Northern Sami.")) }
        let known = |l: &String| ours.contains_key(l) || self.languages.contains_key(l);
        if let Some(l) = self.about.keys().chain(self.texts.keys()).find(|l| !known(l)) { return Some(format!("There is no language \"{l}\". There are nb, nn and en; add others to languages first.")) }
        if let Some(k) = self.texts.values().flat_map(|t| t.keys()).find(|k| !ours["nb"].contains_key(*k)) { return Some(format!("There is no text called \"{k}\". GET /v1/look lists them all under words.")) }
        if self.links.len() > 20 || self.links.iter().any(|l| l.text.trim().is_empty() || !["https://", "http://", "mailto:", "/"].iter().any(|s| l.url.starts_with(s))) { return Some("Every link needs a text and an address that begins with https:// or mailto:, and there can be 20.".into()) }
        // It goes into a page's own frame and into a file of styles, and no further.
        if self.css.len() > 50_000 || serde_json::to_string(self).map_or(true, |s| s.len() > 300_000) { return Some("That is too much: at most 50 000 letters of css, and 300 000 in all.".into()) }
        None
    }
    /// What the pages' own scripts need to know.
    pub fn for_pages(&self) -> String { let mut v = json!(self); if let Some(o) = v.as_object_mut() { o.remove("css"); o.remove("colour"); } v.to_string() }

    /// The colour behind white words, on the pages and in the video.
    pub fn banner(&self) -> Option<String> { self.colour.as_deref().and_then(rgb).map(|c| hex(band(c))) }
    /// With another colour in its place, for one who only wants to see it.
    pub fn style(&self, instead: Option<Rgb>) -> String {
        let mut out = String::new();
        if let Some(c) = instead.or_else(|| self.colour.as_deref().and_then(rgb)) {
            let (l, d) = (light(c), dark(c));
            out += &format!(":root {{ --brand: {}; --band: {}; --on-band: #FFFFFF; --hall: {}; --now: {}; {} }}\n@media (prefers-color-scheme: dark) {{ :root {{ {} }} }}\n", hex(c), hex(band(c)), hex(hall(c)), hex(now(c)), l.vars(), d.vars());
        }
        out + &self.css
    }
}

// ---- colours ----

/// The page and the quieter text in `tokens.css`, by day and by night.
const DAY: (Rgb, Rgb) = ([225.0, 235.0, 244.0], [69.0, 83.0, 106.0]);
const NIGHT: (Rgb, Rgb) = ([17.0, 24.0, 39.0], [174.0, 187.0, 203.0]);

struct Shades { back: Rgb, on_back: Rgb, sky: Rgb }
impl Shades { fn vars(&self) -> String { format!("--fill: {0}; --link: {0}; --on-fill: {1}; --tint: {2};", hex(self.back), hex(self.on_back), hex(self.sky)) } }
fn shades(c: Rgb, (page, soft): (Rgb, Rgb), towards: Rgb) -> Shades {
    let sky = (0..=20).map(|n| mix(c, page, 0.8 + f64::from(n) / 100.0)).find(|s| contrast(*s, soft) >= 4.6).unwrap_or(page);
    Shades { back: until_seen(c, towards, &[page, sky]), on_back: page, sky }
}
fn light(c: Rgb) -> Shades { shades(c, DAY, BLACK) }
fn dark(c: Rgb) -> Shades { shades(c, NIGHT, WHITE) }
/// The band has white words on it wherever it is shown, so it is held against white and not against the page.
fn band(c: Rgb) -> Rgb { shades(c, (WHITE, [76.0, 90.0, 110.0]), BLACK).back }
/// What is on the hall and on what is now, in `tokens.css`: light words, quieter ones, and dark words.
const ON_HALL: (Rgb, Rgb, Rgb) = ([238.0, 243.0, 249.0], [169.0, 184.0, 208.0], [19.0, 28.0, 43.0]);
/// Where the picture is shown: the band's colour, dimmed.
fn hall(c: Rgb) -> Rgb {
    let dim = [10.0, 15.0, 24.0];
    (55..=100).map(|n| mix(band(c), dim, f64::from(n) / 100.0)).find(|h| contrast(ON_HALL.1, mix(*h, ON_HALL.0, 0.14)) >= 4.6).unwrap_or(dim)
}
/// What is on now, in the hall: the colour made light, until dark words can be read on it.
fn now(c: Rgb) -> Rgb { until_seen(mix(c, WHITE, 0.6), WHITE, &[ON_HALL.2, hall(c)]) }

// ---- what is asked for ----

#[derive(Deserialize)]
pub struct Try { colour: Option<String>, #[serde(default)] bare: bool }
pub async fn style(State(app): State<Shared>, Path(slug): Path<String>, Query(q): Query<Try>) -> Result<Response, Refuse> {
    let p = app.db.place(&slug)?.ok_or_else(gone)?;
    Ok(([(header::CONTENT_TYPE, "text/css; charset=utf-8"), (header::CACHE_CONTROL, "public, max-age=60"), (header::X_CONTENT_TYPE_OPTIONS, "nosniff")],  {
        // The clerk's own page takes the colour only: styles made for the public could hide something there.
        let mut look = if q.bare { Look { css: String::new(), ..p.look } } else { p.look };
        // One who tries Svale's own colours asks for none.
        if q.colour.as_deref() == Some("none") { look.colour = None; }
        look.style(q.colour.and_then(|c| rgb(&format!("#{c}"))))
    }).into_response())
}
pub async fn logo(State(app): State<Shared>, Path(slug): Path<String>) -> Result<Response, Refuse> {
    let p = app.db.place(&slug)?.ok_or_else(gone)?;
    let (kind, bytes) = app.db.logo(p.id)?.ok_or_else(gone)?;
    // A drawing can hold a script.  It never runs in a page; this is for one who opens the drawing itself.
    Ok(([(header::CONTENT_TYPE, kind.as_str()), (header::CACHE_CONTROL, "public, max-age=300"), (header::X_CONTENT_TYPE_OPTIONS, "nosniff"), (header::CONTENT_SECURITY_POLICY, "default-src 'none'; style-src 'unsafe-inline'; sandbox")], bytes).into_response())
}
/// Where the logo is, with something that changes when it does; none when there is none.
pub fn logo_at(app: &Shared, p: &Place) -> Option<String> { app.db.logo(p.id).ok().flatten().map(|(_, b)| format!("/api/{}/logo?v={}", p.slug, &hash(&base64::engine::general_purpose::STANDARD.encode(b))[..8])) }

fn told(app: &Shared, p: &Place) -> Value { json!({"look": p.look, "logo": logo_at(app, p), "page": format!("/{}", p.slug)}) }
pub async fn get(State(app): State<Shared>, h: HeaderMap) -> Result<Json<Value>, Refuse> {
    let p = may(&app, &h, READ)?;
    let mut v = told(&app, &p);
    v["words"] = json!(texts());
    Ok(Json(v))
}
pub async fn set(State(app): State<Shared>, h: HeaderMap, Json(look): Json<Look>) -> Result<Json<Value>, Refuse> {
    let p = may(&app, &h, "look")?;
    if let Some(why) = look.wrong() { return Err(Refuse(StatusCode::BAD_REQUEST, why)) }
    app.db.set_look(p.id, &look)?;
    Ok(Json(told(&app, &Place { look, ..p })))
}
fn kind(b: &[u8]) -> Option<&'static str> {
    let text = std::str::from_utf8(&b[..b.len().min(1000)]).ok();
    if b.starts_with(b"\x89PNG\r\n") { Some("image/png") } else if b.starts_with(b"\xff\xd8\xff") { Some("image/jpeg") } else if b.starts_with(b"RIFF") && b.get(8..12) == Some(b"WEBP") { Some("image/webp") }
    else if text.is_some_and(|t| t.trim_start().starts_with('<') && t.contains("<svg")) { Some("image/svg+xml") } else { None }
}
/// The picture itself, or `{"image": …}` with an SVG drawing's text or a picture in base64.
pub async fn set_logo(State(app): State<Shared>, h: HeaderMap, body: Bytes) -> Result<Json<Value>, Refuse> {
    let p = may(&app, &h, "look")?;
    let bad = || Refuse(StatusCode::BAD_REQUEST, "The logo has to be an SVG, PNG, JPEG or WebP picture of at most 500 kB.".into());
    let mut bytes = body.to_vec();
    if h.get(header::CONTENT_TYPE).is_some_and(|t| t.as_bytes().starts_with(b"application/json")) {
        let v: Value = serde_json::from_slice(&body).map_err(|_| bad())?;
        let s = v["image"].as_str().ok_or_else(bad)?;
        bytes = if s.trim_start().starts_with('<') { s.into() } else { base64::engine::general_purpose::STANDARD.decode(s.rsplit(',').next().unwrap_or_default().trim()).map_err(|_| bad())? };
    }
    if bytes.len() > LOGO { return Err(bad()) }
    app.db.set_logo(p.id, Some((kind(&bytes).ok_or_else(bad)?, &bytes)))?;
    Ok(Json(told(&app, &p)))
}
pub async fn drop_logo(State(app): State<Shared>, h: HeaderMap) -> Result<Json<Value>, Refuse> {
    let p = may(&app, &h, "look")?;
    app.db.set_logo(p.id, None)?;
    Ok(Json(told(&app, &p)))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_colour_can_be_read() {
        for n in 0..16 * 16 * 16 {
            let c = [n / 256, n / 16 % 16, n % 16].map(|v| f64::from(v) * 17.0);
            for (s, (page, soft)) in [(light(c), DAY), (dark(c), NIGHT)] {
                for (a, b, what) in [(s.back, page, "a link on the page"), (s.back, s.sky, "a link in a box"), (s.on_back, s.back, "a button's words"), (soft, s.sky, "quiet words in a box")] {
                    assert!(contrast(a, b) >= 4.5, "{}: {what}: {} on {} is {:.2}", hex(c), hex(a), hex(b), contrast(a, b));
                }
            }
            let (hall, now, (words, quiet, dark)) = (hall(c), now(c), ON_HALL);
            for (a, b, what) in [(words, hall, "words in the hall"), (quiet, hall, "quiet words in the hall"), (quiet, mix(hall, words, 0.14), "quiet words on what is pointed at in the hall"), (dark, now, "what is on now")] {
                assert!(contrast(a, b) >= 4.5, "{}: {what}: {} on {} is {:.2}", hex(c), hex(a), hex(b), contrast(a, b));
            }
        }
        assert!((contrast(WHITE, BLACK) - 21.0).abs() < 0.01 && hex(light(rgb("#1B2F5B").unwrap()).back) == "#1B2F5B");
    }
    #[test]
    fn a_look_is_judged() {
        let look = |v: Value| serde_json::from_value::<Look>(v).map_err(|e| e.to_string()).and_then(|l| l.wrong().map_or(Ok(l), Err));
        for bad in [json!({"colour": "red"}), json!({"colour": "#12345G"}), json!({"color": "#123456"}), json!({"texts": {"nb": {"nope": "x"}}}), json!({"texts": {"se": {"live": "x"}}}), json!({"languages": {"nb": "x"}}),
            json!({"links": [{"text": "x", "url": "javascript:alert(1)"}]}), json!({"css": "x".repeat(50_001)})] { assert!(look(bad.clone()).is_err(), "{bad}") }
        let good = look(json!({"colour": "#00663C", "languages": {"se": "Davvisámegiella"}, "texts": {"se": {"live": "Njuolga"}, "nb": {"live": "Direkte"}}, "links": [{"text": "Tilgjengelighet", "url": "https://uustatus.no"}]})).unwrap();
        assert!(good.suggestions && good.style(None).contains("--brand: #00663C"));
        assert!([&b"<?xml version=\"1.0\"?><svg/>"[..], b"\x89PNG\r\n\x1a\n"].iter().all(|b| kind(b).is_some()) && kind(b"<html>").is_none() && kind(b"").is_none());
    }
}
