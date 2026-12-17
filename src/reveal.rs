//! When the hiding dock comes out and goes down, decided apart from Wayland so it can be tested:
//! `app/dock.rs` feeds it the pointer's comings and goings (on the dock, on the strip along the
//! edge, elsewhere) and the timers it asked for, and does what it says (`Effect`). Every case
//! the dock got wrong once has a test below: held out by a pointer left on the edge, gone
//! before the pointer could reach it, a missed leave keeping it out for good.

use crate::dock::Edge;
use std::time::{Duration, Instant};

/// How far a push against the edge (the pointer's own motion, the cursor being stopped by the
/// edge) brings the dock out at once.
pub const PUSH: f32 = 40.0;

/// How long it stays after `msg dock` brings it up untouched (after the pointer leaves, it's
/// `[dock] hide_delay`).
pub const SHOW_FOR: Duration = Duration::from_secs(3);

/// Brought out from somewhere along the edge, the card may be half a screen away: it stays at
/// least this long after coming up, so the pointer can get there before it goes. (With only
/// `hide_delay` it went down while the pointer was still on its way.)
pub const REACH: Duration = Duration::from_millis(1500);

/// The settings it goes by.
#[derive(Clone, Copy, Debug)]
pub struct Timing {
    /// Hides at all (else it's always out and none of this applies).
    pub autohide: bool,
    /// From leaving it to its going down.
    pub hide: Duration,
    /// From resting on the edge to its coming out.
    pub show: Duration,
}

/// What the shell is to do, in order.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Effect {
    Up,
    Down,
    /// Call `hide_due` with this generation after the wait.
    HideIn(Duration, u64),
    /// Call `show_due` with this generation after the wait.
    ShowIn(Duration, u64),
}

#[derive(Default, Debug)]
pub struct Reveal {
    /// Up (or on its way up) rather than down out of sight.
    pub shown: bool,
    /// The pointer is on it.
    pub inside: bool,
    /// The pointer is on the strip along the edge.
    pub on_sensor: bool,
    /// Where along the strip the pointer is.
    pub along: f32,
    /// Where the card is along the strip while it's out (the strip's hole there).
    pub card_span: Option<(f32, f32)>,
    /// Only the newest wait to go down counts.
    hide_gen: u64,
    /// Only the newest wait to come out counts (leaving the strip ends it).
    show_gen: u64,
    /// The `hide_gen` of a wait to go down still to come.
    armed: Option<u64>,
    /// How far the pointer has pushed on against the edge while the dock is in.
    push: f32,
    /// When it last came up: the pointer gets `REACH` from then to get to it.
    came: Option<Instant>,
    out: Vec<Effect>,
}

/// The part of the pointer's motion that goes on into the dock's edge.
pub fn toward(edge: Edge, dx: f32, dy: f32) -> f32 {
    match edge {
        Edge::Bottom => dy,
        Edge::Top => -dy,
        Edge::Left => -dx,
        Edge::Right => dx,
    }
}

// Every public step takes `held`: the dock is in use in ways only the shell knows (a press on
// an app, one being carried, its menu open), which keep it out like the pointer on it does.
impl Reveal {
    pub fn new(shown: bool) -> Reveal {
        Reveal { shown, ..Default::default() }
    }

    /// In use: the pointer on it (or on the strip where the card is), or `held`.
    pub fn busy(&self, held: bool) -> bool {
        self.inside || self.on_card() || held
    }

    /// The pointer on the strip, where the card is: the compositor re-picks the surface only on
    /// motion, so under the card but still on the strip counts as on the dock.
    pub fn on_card(&self) -> bool {
        self.on_sensor && self.card_span.is_some_and(|(start, end)| (start..end).contains(&self.along))
    }

    /// The settings changed: always out now, or out with no one on it.
    pub fn settle(&mut self, t: &Timing, now: Instant, held: bool) -> Vec<Effect> {
        if !t.autohide {
            // A wait begun while it still hid (after `msg dock show`) no longer counts: nothing
            // would bring it back
            self.hide_gen += 1;
            self.show_gen += 1;
            self.armed = None;
            self.show(true, now);
        } else if self.shown && !self.busy(held) {
            self.hide_later(t, t.hide);
        }
        self.take()
    }

    /// The pointer came onto the strip: beside the card if it's out (not the dock, so it goes
    /// after the usual wait), else it comes out after a rest.
    pub fn strip_enter(&mut self, along: f32, t: &Timing, now: Instant, held: bool) -> Vec<Effect> {
        self.along = along;
        self.on_sensor = true;
        self.push = 0.0;
        if self.shown {
            self.beside(t, now, held);
        } else {
            self.hide_gen += 1;
            self.show_soon(t, now, held);
        }
        self.take()
    }

    pub fn strip_motion(&mut self, along: f32, t: &Timing, now: Instant, held: bool) -> Vec<Effect> {
        self.along = along;
        if self.shown {
            self.beside(t, now, held);
        }
        self.take()
    }

    pub fn strip_leave(&mut self, along: f32, t: &Timing, now: Instant, held: bool) -> Vec<Effect> {
        self.along = along;
        self.on_sensor = false;
        // Gone before the wait was over: it was passing by
        self.show_gen += 1;
        if !self.busy(held) {
            let wait = self.reaching(t, now);
            self.hide_later(t, wait);
        }
        self.take()
    }

    /// The pointer reached the dock: it stays, and the grace for reaching it is used up.
    pub fn dock_enter(&mut self, now: Instant) -> Vec<Effect> {
        self.inside = true;
        self.came = None;
        self.hide_gen += 1;
        self.show(true, now);
        self.take()
    }

    pub fn dock_leave(&mut self, t: &Timing) -> Vec<Effect> {
        self.inside = false;
        self.hide_later(t, t.hide);
        self.take()
    }

    /// A press on the dock was let go of (a click or a drop).
    pub fn released(&mut self, t: &Timing) -> Vec<Effect> {
        if !self.inside {
            self.hide_later(t, t.hide);
        }
        self.take()
    }

    /// The pointer entered another surface of ours: whatever leave never came, it's not on the
    /// dock or the strip.
    pub fn elsewhere(&mut self, t: &Timing, now: Instant, held: bool) -> Vec<Effect> {
        if self.inside || self.on_sensor {
            self.inside = false;
            self.on_sensor = false;
            if self.shown && !self.busy(held) {
                let wait = self.reaching(t, now);
                self.hide_later(t, wait);
            }
        }
        self.take()
    }

    /// A press elsewhere ended a press or a carry on the dock that lost its release.
    pub fn pressed_elsewhere(&mut self, t: &Timing, held: bool) -> Vec<Effect> {
        if self.shown && !self.busy(held) {
            self.hide_later(t, t.hide);
        }
        self.take()
    }

    /// The pointer's own motion on into the edge (`toward`): pushing on brings it out at once,
    /// as with the Mac's, even after it went down under a resting pointer.
    pub fn push(&mut self, toward: f32, t: &Timing, now: Instant, held: bool) -> Vec<Effect> {
        if !self.on_sensor || self.shown {
            return Vec::new();
        }
        self.push = (self.push + toward).max(0.0);
        if self.push >= PUSH {
            self.push = 0.0;
            self.show_gen += 1;
            self.show(true, now);
            self.beside(t, now, held);
        }
        self.take()
    }

    pub fn menu_closed(&mut self, t: &Timing) -> Vec<Effect> {
        if self.shown && !self.inside {
            self.hide_later(t, t.hide);
        }
        self.take()
    }

    /// `msg dock [show|hide]`, else up or down; brought up, it stays a while untouched.
    pub fn toggle(&mut self, show: Option<bool>, t: &Timing, now: Instant) -> Vec<Effect> {
        if !t.autohide {
            return Vec::new();
        }
        let on = show.unwrap_or(!self.shown);
        self.show(on, now);
        if on && !self.inside {
            self.hide_later(t, SHOW_FOR);
        }
        self.take()
    }

    /// A wait to go down is over: down, if it's still the newest and nothing holds it.
    pub fn hide_due(&mut self, generation: u64, now: Instant, held: bool) -> Vec<Effect> {
        if self.hide_gen == generation {
            self.armed = None;
            if !self.busy(held) {
                self.show(false, now);
            }
        }
        self.take()
    }

    /// A rest on the edge is over: out, if the pointer is still there.
    pub fn show_due(&mut self, generation: u64, t: &Timing, now: Instant, held: bool) -> Vec<Effect> {
        if self.show_gen == generation && self.on_sensor {
            self.show(true, now);
            self.beside(t, now, held);
        }
        self.take()
    }

    fn take(&mut self) -> Vec<Effect> {
        std::mem::take(&mut self.out)
    }

    fn show(&mut self, on: bool, now: Instant) {
        if self.shown == on {
            return;
        }
        self.shown = on;
        self.came = on.then_some(now);
        self.out.push(if on { Effect::Up } else { Effect::Down });
    }

    /// The wait before going down while the pointer is on its way to the dock but not on it
    /// yet: the usual one, or what's left of `REACH` if it has only just come up.
    fn reaching(&self, t: &Timing, now: Instant) -> Duration {
        let left = self.came.map_or(Duration::ZERO, |at| REACH.saturating_sub(now.saturating_duration_since(at)));
        t.hide.max(left)
    }

    fn hide_later(&mut self, t: &Timing, after: Duration) {
        self.hide_gen += 1;
        if !t.autohide {
            return;
        }
        self.armed = Some(self.hide_gen);
        self.out.push(Effect::HideIn(after, self.hide_gen));
    }

    fn show_soon(&mut self, t: &Timing, now: Instant, held: bool) {
        self.show_gen += 1;
        if t.show.is_zero() || self.shown {
            self.show(true, now);
            self.beside(t, now, held);
            return;
        }
        self.out.push(Effect::ShowIn(t.show, self.show_gen));
    }

    /// The pointer on the strip while the dock is out: beside the card that's not on the dock,
    /// so it goes after the wait, as if the pointer had left (one wait, not one per motion).
    fn beside(&mut self, t: &Timing, now: Instant, held: bool) {
        if !self.shown || self.busy(held) || self.armed == Some(self.hide_gen) {
            return;
        }
        let wait = self.reaching(t, now);
        self.hide_later(t, wait);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const T: Timing = Timing { autohide: true, hide: Duration::from_millis(600), show: Duration::from_millis(200) };

    /// A pretend shell: runs the timers the dock asks for, in time order, as the clock moves on.
    struct Run {
        r: Reveal,
        now: Instant,
        start: Instant,
        timers: Vec<(Instant, Effect)>,
        held: bool,
        /// (ms since start, up?)
        log: Vec<(u64, bool)>,
    }

    impl Run {
        fn new() -> Run {
            let now = Instant::now();
            Run { r: Reveal::new(false), now, start: now, timers: Vec::new(), held: false, log: Vec::new() }
        }

        fn ms(&self) -> u64 {
            self.now.duration_since(self.start).as_millis() as u64
        }

        fn apply(&mut self, effects: Vec<Effect>) {
            for e in effects {
                match e {
                    Effect::Up => self.log.push((self.ms(), true)),
                    Effect::Down => self.log.push((self.ms(), false)),
                    Effect::HideIn(d, _) | Effect::ShowIn(d, _) => self.timers.push((self.now + d, e)),
                }
            }
        }

        /// The clock moves on `ms`, the timers due on the way go off.
        fn wait(&mut self, ms: u64) {
            let end = self.now + Duration::from_millis(ms);
            loop {
                self.timers.sort_by_key(|(at, _)| *at);
                if self.timers.first().is_none_or(|(at, _)| *at > end) {
                    break;
                }
                let (at, e) = self.timers.remove(0);
                self.now = at;
                let effects = match e {
                    Effect::HideIn(_, g) => self.r.hide_due(g, at, self.held),
                    Effect::ShowIn(_, g) => self.r.show_due(g, &T, at, self.held),
                    _ => unreachable!(),
                };
                self.apply(effects);
            }
            self.now = end;
        }

        fn strip_enter(&mut self, along: f32) {
            let e = self.r.strip_enter(along, &T, self.now, self.held);
            self.apply(e);
        }
        fn strip_motion(&mut self, along: f32) {
            let e = self.r.strip_motion(along, &T, self.now, self.held);
            self.apply(e);
        }
        fn strip_leave(&mut self) {
            let along = self.r.along;
            let e = self.r.strip_leave(along, &T, self.now, self.held);
            self.apply(e);
        }
        fn dock_enter(&mut self) {
            let e = self.r.dock_enter(self.now);
            self.apply(e);
        }
        fn dock_leave(&mut self) {
            let e = self.r.dock_leave(&T);
            self.apply(e);
        }
        fn up(&self) -> bool {
            self.r.shown
        }
    }

    #[test]
    fn a_rest_on_the_edge_brings_it_out_and_brushing_past_does_not() {
        let mut run = Run::new();
        run.strip_enter(100.0);
        run.wait(100);
        run.strip_leave();
        run.wait(1000);
        assert!(!run.up(), "a brush shorter than show_delay");
        run.strip_enter(100.0);
        run.wait(250);
        assert!(run.up(), "a rest of show_delay");
    }

    #[test]
    fn a_pointer_left_on_the_edge_beside_it_does_not_hold_it_out() {
        let mut run = Run::new();
        run.strip_enter(100.0);
        run.wait(250);
        assert!(run.up());
        // The card is far along the edge; the pointer stays where it was
        run.r.card_span = Some((800.0, 1100.0));
        for _ in 0..20 {
            run.strip_motion(101.0);
            run.wait(100);
        }
        assert!(!run.up(), "beside the card is not on the dock");
        assert_eq!(run.log.iter().filter(|(_, up)| !up).count(), 1, "one wait, not one per motion");
    }

    #[test]
    fn it_waits_for_a_pointer_on_its_way() {
        let mut run = Run::new();
        run.r.card_span = Some((800.0, 1100.0));
        run.strip_enter(100.0);
        run.wait(200);
        assert!(run.up());
        let came = run.ms();
        // Off the edge, across the wallpaper towards the card: slower than hide_delay
        run.strip_leave();
        run.wait(1000);
        assert!(run.up(), "still within REACH of coming up");
        run.dock_enter();
        run.wait(5000);
        assert!(run.up(), "the pointer on the card holds it");
        run.dock_leave();
        run.wait(599);
        assert!(run.up());
        run.wait(2);
        assert!(!run.up(), "leaving the card: hide_delay, no grace any more");
        assert!(run.log.last().unwrap().0 > came + 6000);
    }

    #[test]
    fn under_the_card_on_the_strip_counts_as_on_the_dock() {
        let mut run = Run::new();
        run.r.card_span = Some((800.0, 1100.0));
        run.strip_enter(900.0);
        run.wait(200);
        assert!(run.up());
        run.wait(5000);
        assert!(run.up(), "resting at the very edge under the card");
        run.strip_motion(500.0);
        run.wait(2000);
        assert!(!run.up(), "along the edge away from it");
    }

    #[test]
    fn a_push_on_against_the_edge_brings_it_back() {
        let mut run = Run::new();
        run.r.card_span = Some((800.0, 1100.0));
        run.strip_enter(100.0);
        run.wait(3000);
        assert!(!run.up(), "went down beside the resting pointer");
        assert!(run.r.push(15.0, &T, run.now, false).is_empty());
        assert!(run.r.push(-5.0, &T, run.now, false).is_empty(), "motion away takes some back");
        let e = run.r.push(toward(Edge::Bottom, 0.0, 30.0), &T, run.now, false);
        assert_eq!(e.first(), Some(&Effect::Up));
        run.apply(e);
        assert!(run.up());
        assert_eq!(toward(Edge::Left, -3.0, 9.0), 3.0);
    }

    #[test]
    fn being_held_keeps_it_out_and_a_lost_leave_does_not() {
        let mut run = Run::new();
        run.strip_enter(100.0);
        run.wait(200);
        run.dock_enter();
        // A drag off the card: the leave comes, the press holds it
        run.held = true;
        run.dock_leave();
        run.wait(3000);
        assert!(run.up(), "held by a carry or its menu");
        run.held = false;
        let e = run.r.menu_closed(&T);
        run.apply(e);
        run.wait(700);
        assert!(!run.up());

        // Out again, and the leave never comes: the pointer turns up on another surface
        run.r.card_span = Some((0.0, 0.0));
        run.strip_enter(100.0);
        run.wait(200);
        run.dock_enter();
        let e = run.r.elsewhere(&T, run.now, false);
        run.apply(e);
        run.wait(700);
        assert!(!run.up(), "the missed leave doesn't keep it out");
    }

    #[test]
    fn a_keybind_shows_it_for_a_while_and_always_out_ignores_hiding() {
        let mut run = Run::new();
        let e = run.r.toggle(None, &T, run.now);
        run.apply(e);
        run.wait(2900);
        assert!(run.up());
        run.wait(200);
        assert!(!run.up(), "SHOW_FOR untouched");

        let always = Timing { autohide: false, ..T };
        let mut r = Reveal::new(false);
        assert_eq!(r.settle(&always, Instant::now(), false), [Effect::Up]);
        assert!(r.toggle(Some(false), &always, Instant::now()).is_empty());
        assert!(r.dock_leave(&always).is_empty(), "no waits to go down");
        assert!(r.shown);
    }

    #[test]
    fn a_wait_to_go_down_ends_when_hiding_is_turned_off() {
        let mut run = Run::new();
        let e = run.r.toggle(Some(true), &T, run.now);
        run.apply(e);
        run.wait(1000);
        let always = Timing { autohide: false, ..T };
        let e = run.r.settle(&always, run.now, false);
        run.apply(e);
        run.wait(5000);
        assert!(run.up(), "the wait `msg dock show` began is dropped");
        // Hiding again, it goes as usual
        let e = run.r.settle(&T, run.now, false);
        run.apply(e);
        run.wait(700);
        assert!(!run.up());
    }
}
