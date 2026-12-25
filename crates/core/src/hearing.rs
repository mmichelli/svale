//! Words the speech engine can't know: the names of people and places here.
//! It takes no list itself, so what it wrote is put right afterwards.
//!
//! A list has one word or name on each line.  `heard = right` always puts the
//! second in place of the first.  Any other word takes the place of one that
//! sounds the same when read aloud, and only then: a caption must not say
//! something nobody said.

/// Shorter ones sound like too many others.
const SHORTEST: usize = 5;
pub const MOST: usize = 2000;

struct Known { right: String, sounds: Vec<char>, words: usize }
#[derive(Default)]
pub struct Words { always: Vec<(Vec<String>, String)>, known: Vec<Known> }

impl Words {
    pub fn new<'a>(lists: impl IntoIterator<Item = &'a str>) -> Words {
        let mut w = Words::default();
        for line in lists {
            if let Some((heard, right)) = line.split_once('=') {
                let heard: Vec<String> = split(heard).map(|(a, b)| heard[a..b].to_lowercase()).collect();
                if !heard.is_empty() && !right.trim().is_empty() { w.always.push((heard, right.trim().into())) }
            } else if line.chars().filter(|c| c.is_alphabetic()).count() >= SHORTEST {
                w.known.push(Known { right: line.trim().into(), sounds: sounds(line), words: split(line).count() });
            }
        }
        // The longest first, so that a full name goes before a part of it.
        w.always.sort_by_key(|(h, _)| std::cmp::Reverse(h.len()));
        w.known.sort_by_key(|k| std::cmp::Reverse(k.sounds.len()));
        w
    }

    pub fn correct(&self, text: &str) -> String {
        let at: Vec<(usize, usize)> = split(text).collect();
        let (mut out, mut done, mut i) = (String::with_capacity(text.len()), 0, 0);
        while i < at.len() {
            let Some((n, right)) = self.find(text, &at[i..]) else { i += 1; continue };
            out.push_str(&text[done..at[i].0]); out.push_str(&right);
            done = at[i + n - 1].1;
            i += n;
        }
        out + &text[done..]
    }

    /// What the words from here on should be, and how many of them it is about.
    fn find(&self, text: &str, at: &[(usize, usize)]) -> Option<(usize, String)> {
        // Only a space or a hyphen may stand between words that belong together.
        let together = |n: usize| at.len() >= n && at[..n].windows(2).all(|w| matches!(&text[w[0].1..w[1].0], " " | "-"));
        for (heard, right) in &self.always {
            if together(heard.len()) && heard.iter().zip(at).all(|(h, (a, b))| text[*a..*b].to_lowercase() == *h) { return Some((heard.len(), right.clone())) }
        }
        for n in (1..=5).rev().filter(|n| together(*n)) {
            let said = &text[at[0].0..at[n - 1].1];
            if said.chars().filter(|c| c.is_alphabetic()).count() < SHORTEST { continue }
            let same = |k: &&Known, said: &str| k.words.abs_diff(n) <= 1 && sounds(said) == k.sounds;
            // The very word, however it is written: `skogen` is not `Skogen`.
            if self.known.iter().any(|k| k.right.to_lowercase() == said.to_lowercase()) { return None }
            if let Some(k) = self.known.iter().find(|k| same(k, said)) { return Some((n, k.right.clone())) }
            if let Some(k) = said.strip_suffix('s').and_then(|s| self.known.iter().find(|k| k.right.to_lowercase() != s.to_lowercase() && same(k, s))) { return Some((n, format!("{}s", k.right))) }
        }
        None
    }
}

/// Where each word begins and ends.
fn split(s: &str) -> impl Iterator<Item = (usize, usize)> + '_ {
    let mut all = s.char_indices().peekable();
    std::iter::from_fn(move || {
        let (a, _) = all.by_ref().find(|(_, c)| c.is_alphanumeric())?;
        while all.peek().is_some_and(|(_, c)| c.is_alphanumeric()) { all.next(); }
        Some((a, all.peek().map_or(s.len(), |(b, _)| *b)))
    })
}

/// Roughly how it sounds in Norwegian: what is written in several ways becomes one.
fn sounds(s: &str) -> Vec<char> {
    let mut s: String = s.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect();
    for (a, b) in [("skj", "ʃ"), ("sj", "ʃ"), ("sch", "ʃ"), ("kj", "ç"), ("tj", "ç"), ("hj", "j"), ("gj", "j"), ("hv", "v"), ("w", "v"), ("ph", "f"), ("th", "t"), ("dt", "t"), ("ck", "k"), ("ch", "k"), ("c", "k"), ("q", "k"), ("x", "ks"), ("z", "s"), ("aa", "å"), ("å", "o"), ("ä", "e"), ("æ", "e"), ("ö", "ø"), ("ü", "y"), ("é", "e"), ("rd", "r"), ("nd", "n"), ("ld", "l")] {
        s = s.replace(a, b);
    }
    let mut v: Vec<char> = s.chars().collect();
    v.dedup();
    v
}
/// What is wrong with a list, for the one who wrote it.
pub fn wrong(list: &[String]) -> Option<String> {
    if list.len() > MOST { return Some(format!("Use at most {MOST} words.")) }
    list.iter().find(|l| l.len() > 200 || l.split_once('=').is_some_and(|(a, b)| a.trim().is_empty() || b.trim().is_empty())).map(|l| format!("\"{}\" has to be a word, or what is heard = what is right.", l.chars().take(60).collect::<String>()))
}
/// One entry from each line that has something on it.
pub fn list(text: &str) -> Vec<String> { text.lines().map(|l| l.split_whitespace().collect::<Vec<_>>().join(" ")).filter(|l| !l.is_empty()).collect() }

#[cfg(test)]
mod tests {
    use super::*;
    fn put_right(list: &[&str], said: &str) -> String { Words::new(list.iter().copied()).correct(said) }
    #[test]
    fn names_are_put_right() {
        for (known, said, right) in [
            ("Elvebakken", "Ny skolevei ved elve bakken, og mer", "Ny skolevei ved Elvebakken, og mer"),
            ("Nordmann", "Kari Normann har ordet.", "Kari Nordmann har ordet."),
            ("Sjøholt", "fra Skjøholdt til byen", "fra Sjøholt til byen"),
            ("Kristoffersen", "Christoffersens forslag", "Kristoffersens forslag"),
            ("Haakonsvern", "på Håkonsvern", "på Haakonsvern"),
            ("Øvre Svaledal", "i øvre svale dal i dag", "i Øvre Svaledal i dag"),
            ("rodnanden = rådmannen", "Rodnanden foreslår", "rådmannen foreslår"),
            ("en skole vei=en skolevei", "Vi vil ha en skole vei.", "Vi vil ha en skolevei."),
        ] { assert_eq!(put_right(&[known], said), right) }
    }
    #[test]
    fn nothing_else_is_touched() {
        for (known, said) in [
            ("Skogen", "Vi går i skogen."), ("Regulering", "reguleringa er vedtatt"), ("Regulering", "reguleringen er vedtatt"), ("Lie", "det vil li på seg"), ("Moen", "mon det"),
            ("Hansen", "Hanssons gate"), ("Elvebakken", "elve. Bakken er bratt"), ("Solberg", "Solborg sa"), ("Johansen", "Johanson sa"), ("Sentrumsgata", "sentromsgata"), ("Nordmann", "nordmenn"), ("Bakken", "banken"), ("", "ingenting"), ("=", "="), ("a=", "a"),
        ] { assert_eq!(put_right(&[known], said), said, "with {known}") }
        assert_eq!(put_right(&["Øvre Svaledal", "Svaledal"], "Øvre Svaledal og Svaledal"), "Øvre Svaledal og Svaledal");
    }
    #[test]
    fn a_list_is_read_and_judged() {
        assert_eq!(list(" Elve  bakken\n\n a = b \n"), ["Elve bakken", "a = b"]);
        assert!(wrong(&list("Elvebakken\na = b")).is_none() && wrong(&["a =".into()]).is_some() && wrong(&vec!["ord".into(); MOST + 1]).is_some());
    }
}
