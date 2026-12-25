//! Which agenda item the meeting is on.  The clerk, the server's API and an
//! assistant all move it here, by the same rules.  Items are counted from 1,
//! as people see them.
use crate::link::Item;
use serde_json::Value;

/// A move forward that is taken back within this time was a mistake.
const MISTAKE_MS: u64 = 30_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum To { Next, Previous, Item(usize), Nothing,
    /// Back to where it was: the move was a mistake.
    Undo(Option<usize>) }

impl To {
    /// `"next"`, `"previous"`, an item's number, or null for none; `{"undo": 3}` takes a move back to where it was.
    pub fn read(v: &Value) -> Result<To, String> {
        match v {
            Value::Null => Ok(To::Nothing),
            Value::Object(o) if o.contains_key("undo") => match To::read(&o["undo"])? { To::Nothing => Ok(To::Undo(None)), To::Item(n) => Ok(To::Undo(Some(n))), _ => Err("Say which item it was on.".into()) },
            Value::String(s) if s == "next" => Ok(To::Next),
            Value::String(s) if s == "previous" => Ok(To::Previous),
            v => v.as_u64().and_then(|n| usize::try_from(n).ok()).filter(|n| *n > 0).map(To::Item).ok_or("Say \"next\", \"previous\", or an item's number, counted from 1.".into()),
        }
    }
}

/// Move to an item.  Asking for the one it is on already changes nothing, so
/// asking twice does no harm.  `on_air` is the meeting's time, if the public
/// is watching.
pub fn go(agenda: &mut [Item], now: &mut Option<usize>, to: To, on_air: Option<u64>) -> Result<(), String> {
    let last = agenda.len();
    if last == 0 { return Err("The agenda is empty.".into()) }
    let new = match to {
        To::Nothing | To::Undo(None) => None,
        To::Item(n) | To::Undo(Some(n)) if n <= last => Some(n),
        To::Item(n) | To::Undo(Some(n)) => return Err(format!("There is no item {n}. The last is {last}.")),
        To::Next if *now == Some(last) => return Err("This is the last item.".into()),
        To::Next => Some(now.map_or(1, |n| n + 1)),
        To::Previous => Some(now.filter(|n| *n > 1).ok_or("There is no item before this one.")? - 1),
    };
    if let (Some(old), Some(at)) = (*now, on_air) {
        // The one that was reached by mistake has not been treated yet.
        let left = &mut agenda[old - 1].at_ms;
        if (matches!(to, To::Undo(_)) || new.is_some_and(|n| n < old)) && left.is_some_and(|t| at.saturating_sub(t) < MISTAKE_MS) { *left = None }
    }
    *now = new;
    begin(agenda, *now, on_air);
    Ok(())
}

/// An item begins when the public first sees it.  Coming back to it later
/// does not move its beginning.
pub fn begin(agenda: &mut [Item], now: Option<usize>, on_air: Option<u64>) {
    if let Some(i) = now.and_then(|n| agenda.get_mut(n - 1)) { i.at_ms = i.at_ms.or(on_air) }
}

/// A new agenda in place of the old.  An item that keeps its name keeps its
/// time, wherever it is moved; so does one whose name was only put right, and
/// the meeting stays on the one it was on.
pub fn replace(old: &[Item], now: Option<usize>, mut new: Vec<Item>) -> (Vec<Item>, Option<usize>) {
    // Which old item each new one is.  Each is used once: two items may have the same name.
    let mut was: Vec<Option<usize>> = vec![None; new.len()];
    for (n, i) in new.iter().enumerate() { was[n] = (0..old.len()).find(|o| old[*o].title == i.title && !was.contains(&Some(*o))) }
    let gone: Vec<usize> = (0..old.len()).filter(|o| !was.contains(&Some(*o))).collect();
    let unknown: Vec<usize> = (0..new.len()).filter(|n| was[*n].is_none()).collect();
    // As many new names as old ones that are gone: they were renamed.  Otherwise only one that stands where it stood.
    if gone.len() == unknown.len() { for (o, n) in gone.into_iter().zip(unknown) { was[n] = Some(o) } }
    else { for n in unknown { if gone.contains(&n) { was[n] = Some(n) } } }
    for (i, o) in new.iter_mut().zip(&was) { i.at_ms = i.at_ms.or_else(|| old[(*o)?].at_ms) }
    let on = now.and_then(|n| was.iter().position(|w| *w == Some(n - 1))).map(|i| i + 1);
    (new, on)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn three() -> Vec<Item> { ["A", "B", "C"].map(|t| Item { title: t.into(), at_ms: None }).into() }
    fn times(a: &[Item]) -> Vec<Option<u64>> { a.iter().map(|i| i.at_ms).collect() }

    #[test]
    fn an_item_begins_when_it_is_first_reached_on_air() {
        let (mut a, mut now) = (three(), None);
        go(&mut a, &mut now, To::Next, None).unwrap();
        assert_eq!((now, times(&a)), (Some(1), vec![None; 3]));
        begin(&mut a, now, Some(5));
        go(&mut a, &mut now, To::Item(3), Some(100_000)).unwrap();
        go(&mut a, &mut now, To::Item(1), Some(200_000)).unwrap();
        go(&mut a, &mut now, To::Item(1), Some(210_000)).unwrap();
        assert_eq!((now, times(&a)), (Some(1), vec![Some(5), None, Some(100_000)]));
    }

    #[test]
    fn a_mistake_taken_back_leaves_nothing() {
        let (mut a, mut now) = (three(), Some(1));
        go(&mut a, &mut now, To::Next, Some(1000)).unwrap();
        go(&mut a, &mut now, To::Previous, Some(9000)).unwrap();
        assert_eq!(times(&a), [Some(9000), None, None]);
    }

    #[test]
    fn a_leap_back_that_is_undone_leaves_nothing_either() {
        let (mut a, mut now) = (three(), Some(3));
        a[2].at_ms = Some(1000);
        go(&mut a, &mut now, To::Item(1), Some(90_000)).unwrap();
        go(&mut a, &mut now, To::read(&serde_json::json!({"undo": 3})).unwrap(), Some(95_000)).unwrap();
        assert_eq!((now, times(&a)), (Some(3), vec![None, None, Some(1000)]));
        // The very first move, too.
        let (mut a, mut now) = (three(), None);
        go(&mut a, &mut now, To::Next, Some(5)).unwrap();
        go(&mut a, &mut now, To::read(&serde_json::json!({"undo": null})).unwrap(), Some(900)).unwrap();
        assert_eq!((now, times(&a)), (None, vec![None; 3]));
        assert!(To::read(&serde_json::json!({"undo": "next"})).is_err());
    }

    #[test]
    fn it_stops_at_both_ends() {
        let (mut a, mut now) = (three(), Some(3));
        assert!(go(&mut a, &mut now, To::Next, None).is_err());
        assert!(go(&mut a, &mut now, To::Item(4), None).is_err());
        now = Some(1);
        assert!(go(&mut a, &mut now, To::Previous, None).is_err());
        assert_eq!(now, Some(1));
        assert!(To::read(&serde_json::json!(0)).is_err() && To::read(&serde_json::json!("2")).is_err());
    }

    #[test]
    fn a_new_agenda_keeps_the_place() {
        let mut old = three();
        old[1].at_ms = Some(7);
        let (new, now) = replace(&old, Some(2), ["X", "A", "B"].map(|t| Item { title: t.into(), at_ms: None }).into());
        assert_eq!((times(&new), now), (vec![None, None, Some(7)], Some(3)));
        assert_eq!(replace(&old, Some(2), vec![]).1, None);
        let named = |t: &[&str]| t.iter().map(|t| Item { title: (*t).into(), at_ms: None }).collect::<Vec<_>>();
        // A spelling put right, also while another item is added.
        assert_eq!(replace(&old, Some(2), named(&["A", "Bee", "C"])), (vec![old[0].clone(), Item { title: "Bee".into(), at_ms: Some(7) }, old[2].clone()], Some(2)));
        assert_eq!(replace(&old, Some(2), named(&["A", "Bee", "C", "D"])).1, Some(2));
        // Two items with one name are still two.
        let two = [Item { title: "R".into(), at_ms: Some(1) }, Item { title: "R".into(), at_ms: None }];
        assert_eq!(times(&replace(&two, Some(2), named(&["R", "R"])).0), [Some(1), None]);
    }
}
