//! The bar out of sight (`autohide`): it keeps its surface, but draws nothing and takes the
//! pointer only on a 2-pixel strip along its edge of the screen, and leaves its room to windows
//! (exclusive zone 0). Touching the strip brings it out; it goes again a moment after the
//! pointer leaves, unless one of its menus is open or its items are being arranged.
//! `msg bar show|hide|toggle` does the same from the keyboard (out for a few seconds).

use super::*;

/// How long it stays after the pointer leaves it.
const HIDE_AFTER: Duration = Duration::from_millis(500);
/// How long it stays after `msg bar show` brings it out untouched.
const SHOW_FOR: Duration = Duration::from_secs(3);

impl App {
    /// The bar hides only when asked and when it isn't the frame's edge.
    pub(super) fn bar_hides(&self) -> bool {
        self.config.autohide && !self.theme.framed()
    }

    /// The room the bar keeps from windows (and from the panels that sit just off it).
    pub(super) fn bar_zone(&self) -> f32 {
        if self.bar_hides() { 0.0 } else { self.theme.reserve() }
    }

    /// What the bar covers without keeping it from others: panels that sit just off the bar
    /// (exclusive zone 0, so the compositor put them past its room) add it to their margin, to
    /// stay where they were and clear of the bar when it comes out.
    pub(super) fn bar_overlap(&self) -> f32 {
        self.theme.reserve() - self.bar_zone()
    }

    /// Out: always when it doesn't hide, else while it's wanted or in use.
    fn bar_wants_out(&self, index: usize) -> bool {
        let Some(bar) = self.bars.get(index) else { return false };
        !self.bar_hides()
            || bar.out
            || bar.inside
            || self.popup.as_ref().is_some_and(|p| p.parent == bar.surf.id)
            || self.bar_arrange.mode
            || self.bar_carry.as_ref().is_some_and(|c| c.bar == index)
    }

    /// Each bar out or in as it should be now: its pointer strip follows at once (with a commit
    /// of its own, so it doesn't wait for a frame that may be a while coming), and it redraws to
    /// slide.
    pub(super) fn sync_bar_reveal(&mut self) {
        for index in 0..self.bars.len() {
            let out = self.bar_wants_out(index);
            if self.bars[index].revealed == out {
                continue;
            }
            self.bars[index].revealed = out;
            log::debug!("bar on {} {}", self.bars[index].output_name, if out { "out" } else { "in" });
            if self.bars[index].surf.configured {
                self.set_input_region(&self.bars[index]);
                self.bars[index].layer.commit();
            }
            self.bars[index].surf.dirty = true;
            if !out {
                self.bars[index].surf.hovered = None;
                self.bars[index].surf.target = None;
            }
        }
    }

    /// Back in a moment from now, unless the pointer has come back by then.
    pub(super) fn bar_hide_later(&mut self, index: usize, after: Duration) {
        let Some(bar) = self.bars.get_mut(index) else { return };
        bar.hide_gen += 1;
        if !self.config.autohide {
            return;
        }
        let (output, generation) = (bar.output.clone(), bar.hide_gen);
        let _ = self.handle.insert_source(Timer::from_duration(after), move |_, _, app| {
            if let Some(bar) = app.bars.iter_mut().find(|b| b.output == output)
                && bar.hide_gen == generation
                && !bar.inside
            {
                bar.out = false;
                app.sync_bar_reveal();
            }
            TimeoutAction::Drop
        });
    }

    /// The pointer came onto a bar (`Some(true)`), left it (`Some(false)`), or went onto some
    /// other surface of ours, which says it's on no bar (`None`: a missed leave can't keep a
    /// bar out for good).
    pub(super) fn bar_pointer(&mut self, index: Option<usize>, entered: bool) {
        for i in 0..self.bars.len() {
            let here = Some(i) == index;
            if here && entered {
                self.bars[i].inside = true;
                self.bars[i].out = true;
                self.bars[i].hide_gen += 1;
            } else if self.bars[i].inside {
                self.bars[i].inside = false;
                self.bar_hide_later(i, HIDE_AFTER);
            }
        }
        self.sync_bar_reveal();
    }

    /// A menu closed: its bar goes in again after the usual moment, if the pointer isn't on it.
    pub(super) fn bar_menu_closed(&mut self, bar_id: u32) {
        if let Some(index) = self.bars.iter().position(|b| b.surf.id == bar_id) {
            // The menu kept it out; now it's the pointer's say
            self.bars[index].out = true;
            if !self.bars[index].inside {
                self.bar_hide_later(index, HIDE_AFTER);
            }
        }
    }

    /// `msg bar show|hide|toggle`: every bar, out for a few seconds (or until the pointer
    /// leaves it, if it comes onto it), or in at once.
    pub(super) fn toggle_bar(&mut self, show: Option<bool>) {
        if !self.bar_hides() {
            return;
        }
        let on = show.unwrap_or_else(|| !self.bars.iter().any(|b| b.revealed));
        for index in 0..self.bars.len() {
            self.bars[index].out = on;
            self.bars[index].hide_gen += 1;
            if on && !self.bars[index].inside {
                self.bar_hide_later(index, SHOW_FOR);
            }
            if !on {
                self.bars[index].inside = false;
            }
        }
        if !on {
            self.close_menu();
        }
        self.sync_bar_reveal();
    }
}
