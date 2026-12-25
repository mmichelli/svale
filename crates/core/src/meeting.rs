//! The meeting's state and who may change it: `spec/Meeting.tla`, as code.
//! A rule is changed there first.
use serde::{Deserialize, Serialize};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum State { Idle, Active, Recess, Closed, Ended }

/// What the media helper does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    /// The room is sent, recorded and heard by the speech engine.
    Live,
    /// The recess picture and silence are sent and recorded.
    Slate,
    /// Nothing is sent, recorded or heard.
    Shut,
}

/// Who asks.  Everything that is not the clerk at the window is `Outside`:
/// the server's API and an AI assistant alike.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Who { Clerk, Outside }

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Command { pub n: u64, pub mode: Mode }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Asked {
    /// Tell the media helper this, once `Station::kept` is on disk.
    Tell(Command),
    /// It counts, and the media helper is told when it is back (`media_back`).
    Later,
    /// The clerk is shown that somebody wants the room on air.
    Offered,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refused {
    NotFrom(State, State),
    OnlyTheClerk,
}

impl fmt::Display for Refused {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Refused::NotFrom(from, to) => write!(f, "A meeting that is {} can't go to {}.", from.name(), to.name()),
            Refused::OnlyTheClerk => f.write_str("Only the person in the room can do this."),
        }
    }
}

impl State {
    pub fn mode(self) -> Mode {
        match self { State::Active => Mode::Live, State::Recess => Mode::Slate, _ => Mode::Shut }
    }
    pub fn may(self, to: State) -> bool {
        use State::*;
        matches!((self, to), (Idle, Active | Closed | Ended) | (Active, Recess | Closed | Ended)
            | (Recess, Active | Closed | Ended) | (Closed, Active | Recess | Ended))
    }
    fn name(self) -> &'static str {
        match self { State::Idle => "not started", State::Active => "on air", State::Recess => "in recess", State::Closed => "in closed session", State::Ended => "ended" }
    }
}

/// What has to be on disk before the media helper is told anything.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Kept {
    pub want: State,
    /// Which start of the computer this was, to tell a crash from a power cut.
    pub boot: String,
}

#[derive(Debug, Clone)]
pub struct Station { want: State, shown: Option<State>, n: u64, up: bool, offer: bool, boot: String }

impl Station {
    /// A new meeting.  The media helper is not running yet; see `media_back`.
    pub fn new(boot: &str) -> Station {
        Station { want: State::Idle, shown: None, n: 0, up: false, offer: false, boot: boot.into() }
    }

    /// The meeting that was under way when this program last ran.  After a
    /// crash it carries on.  After the computer was down nobody knows for how
    /// long, so a room that was on air comes back in recess.
    pub fn resumed(kept: &Kept, boot: &str) -> Station {
        let cut = kept.boot != boot || boot.is_empty();
        let want = if cut && kept.want == State::Active { State::Recess } else { kept.want };
        Station { want, ..Station::new(boot) }
    }

    pub fn kept(&self) -> Kept { Kept { want: self.want, boot: self.boot.clone() } }
    pub fn want(&self) -> State { self.want }
    /// What the window may say; `None` while a change is under way.
    pub fn shown(&self) -> Option<State> { self.shown }
    /// Whether somebody outside has asked for the room to go on air.
    pub fn offered(&self) -> bool { self.offer }

    pub fn ask(&mut self, who: Who, to: State) -> Result<Asked, Refused> {
        if who == Who::Outside && !matches!(self.want, State::Active | State::Recess) && to != State::Active { return Err(Refused::OnlyTheClerk) }
        if !self.want.may(to) { return Err(Refused::NotFrom(self.want, to)) }
        if who == Who::Outside {
            match to {
                State::Active => { self.offer = true; return Ok(Asked::Offered) }
                State::Recess | State::Ended => {}
                _ => return Err(Refused::OnlyTheClerk),
            }
        }
        self.want = to;
        self.offer = false;
        Ok(if self.up { Asked::Tell(self.tell()) } else { Asked::Later })
    }

    /// The clerk says no to an offer.
    pub fn decline(&mut self) { self.offer = false }

    /// The media helper has done command `n`.  Only the newest one counts.
    pub fn done(&mut self, n: u64) { if self.up && n == self.n { self.shown = Some(self.want) } }

    pub fn media_fell(&mut self) { self.up = false; self.shown = None }

    /// The media helper runs (again), shut: it is told what is wanted.
    pub fn media_back(&mut self) -> Command { self.up = true; self.tell() }

    fn tell(&mut self) -> Command {
        self.n += 1;
        self.shown = None;
        Command { n: self.n, mode: self.want.mode() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn running() -> Station { let mut s = Station::new("b1"); let c = s.media_back(); s.done(c.n); s }
    fn go(s: &mut Station, to: State) -> Command {
        let Ok(Asked::Tell(c)) = s.ask(Who::Clerk, to) else { panic!("refused {to:?}") };
        c
    }

    #[test]
    fn closed_is_said_only_when_it_is() {
        let mut s = running();
        let on = go(&mut s, State::Active);
        s.done(on.n);
        let shut = go(&mut s, State::Closed);
        assert_eq!((s.shown(), shut.mode), (None, Mode::Shut));
        s.done(on.n); // a late answer to the older command
        assert_eq!(s.shown(), None);
        s.done(shut.n);
        assert_eq!(s.shown(), Some(State::Closed));
    }

    #[test]
    fn nobody_outside_puts_the_room_on_air() {
        for from in [State::Idle, State::Recess, State::Closed] {
            let mut s = running();
            if from != State::Idle { go(&mut s, State::Active); go(&mut s, from); }
            assert_eq!(s.ask(Who::Outside, State::Active), Ok(Asked::Offered), "{from:?}");
            assert_eq!(s.want(), from);
            assert!(s.offered());
            go(&mut s, State::Active);
            assert!(!s.offered());
        }
    }

    #[test]
    fn a_meeting_that_has_not_begun_is_dropped_by_the_clerk_alone() {
        let mut s = running();
        assert_eq!(s.ask(Who::Outside, State::Ended), Err(Refused::OnlyTheClerk));
        assert_eq!(go(&mut s, State::Ended).mode, Mode::Shut);
        assert!(s.ask(Who::Clerk, State::Active).is_err());
    }

    #[test]
    fn outside_may_take_the_room_off_air_and_no_more() {
        let mut s = running();
        assert_eq!(s.ask(Who::Outside, State::Closed), Err(Refused::OnlyTheClerk));
        go(&mut s, State::Active);
        assert_eq!(s.ask(Who::Outside, State::Closed), Err(Refused::OnlyTheClerk));
        assert!(matches!(s.ask(Who::Outside, State::Recess), Ok(Asked::Tell(_))));
        go(&mut s, State::Closed);
        assert_eq!(s.ask(Who::Outside, State::Recess), Err(Refused::OnlyTheClerk));
        assert_eq!(s.ask(Who::Outside, State::Ended), Err(Refused::OnlyTheClerk));
    }

    #[test]
    fn a_crash_carries_on_and_a_power_cut_waits_for_the_clerk() {
        let mut s = running();
        go(&mut s, State::Active);
        assert_eq!(Station::resumed(&s.kept(), "b1").want(), State::Active);
        assert_eq!(Station::resumed(&s.kept(), "b2").want(), State::Recess);
        go(&mut s, State::Closed);
        for boot in ["b1", "b2"] {
            let mut back = Station::resumed(&s.kept(), boot);
            assert_eq!(back.media_back().mode, Mode::Shut);
        }
    }

    #[test]
    fn a_media_helper_that_fell_is_told_again() {
        let mut s = running();
        let on = go(&mut s, State::Active);
        s.media_fell();
        s.done(on.n);
        assert_eq!(s.shown(), None);
        let again = s.media_back();
        assert_eq!(again.mode, Mode::Live);
        s.done(again.n);
        assert_eq!(s.shown(), Some(State::Active));
        // Closing the meeting counts even while there is nobody to tell.
        s.media_fell();
        assert_eq!(s.ask(Who::Clerk, State::Closed), Ok(Asked::Later));
        assert_eq!((s.shown(), s.media_back().mode), (None, Mode::Shut));
    }
}
