//! Colours, and whether they can be told apart: for the public's pages, the
//! windows, and what is drawn on the picture.

pub type Rgb = [f64; 3];
pub const WHITE: Rgb = [255.0; 3];
pub const BLACK: Rgb = [0.0; 3];

/// `#rrggbb`, and nothing else, since it ends up in styles.
pub fn rgb(s: &str) -> Option<Rgb> {
    let n = u32::from_str_radix(s.strip_prefix('#').filter(|s| s.len() == 6 && s.bytes().all(|b| b.is_ascii_hexdigit()))?, 16).ok()?;
    Some([16, 8, 0].map(|b| f64::from(n >> b & 255)))
}
pub fn hex(c: Rgb) -> String { format!("#{:02X}{:02X}{:02X}", c[0].round() as u8, c[1].round() as u8, c[2].round() as u8) }
pub fn mix(a: Rgb, b: Rgb, much: f64) -> Rgb { [0, 1, 2].map(|i| (a[i] + (b[i] - a[i]) * much).round()) }
/// How light a colour is, from 0 to 1, as WCAG counts it.
pub fn light(c: Rgb) -> f64 {
    let [r, g, b] = c.map(|v| { let v = v / 255.0; if v <= 0.040_45 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) } });
    0.2126 * r + 0.7152 * g + 0.0722 * b
}
/// How well one is seen on the other, from 1 to 21, as WCAG counts it.
pub fn contrast(a: Rgb, b: Rgb) -> f64 {
    let (a, b) = (light(a), light(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}
/// As near to `c` as it can be and still be seen well on every one of `on`.
pub fn until_seen(c: Rgb, towards: Rgb, on: &[Rgb]) -> Rgb { (0..=50).map(|n| mix(c, towards, f64::from(n) / 50.0)).find(|c| on.iter().all(|o| contrast(*c, *o) >= 4.6)).unwrap_or(towards) }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_colour_is_a_colour() {
        assert_eq!(rgb("#1B2F5B").map(hex).as_deref(), Some("#1B2F5B"));
        for no in ["1B2F5B", "#1B2F5", "#1B2F5B; } * { opacity: 0", "#ééé", ""] { assert_eq!(rgb(no), None, "{no}") }
        assert_eq!(contrast(WHITE, BLACK).round(), 21.0);
    }
}
