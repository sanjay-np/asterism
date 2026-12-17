//! The day panel as the app runs it: opening it under the clock, typing into its task field and
//! notes, ticking tasks off, and writing the files back a moment after the last change.

use std::time::{Duration, Instant};

use smithay_client_toolkit::seat::keyboard::{KeyEvent, Keysym};
use smithay_client_toolkit::shell::wlr_layer::{Anchor, KeyboardInteractivity, Layer};

use super::App;
use super::shell::PanelKind;
use crate::day::{Day, Trouble};
use crate::i18n::{tr, trf};
use crate::model::{Command, Note};
use crate::popups;

/// How long after the last change the files are written (typing a note shouldn't write a file
/// for every letter).
const SAVE_AFTER: Duration = Duration::from_secs(1);

/// How long until a write that failed is tried again (a full disk, a folder not mounted).
const RETRY_AFTER: Duration = Duration::from_secs(30);

/// Which of the panel's fields has the keyboard.
pub(super) const TASK_FIELD: u8 = 1;
pub(super) const NOTES_FIELD: u8 = 2;

impl App {
    pub(super) fn day_folder(&self) -> std::path::PathBuf {
        crate::day::folder(&self.config.day.folder)
    }

    pub(super) fn toggle_day(&mut self, open: Option<bool>) {
        let showing = self.panel_index(PanelKind::Day).is_some();
        match (open, showing) {
            (Some(true), true) | (Some(false), false) => {}
            (_, true) => self.close_day(),
            (_, false) => {
                self.close_menu();
                self.close_panel(PanelKind::Control);
                self.close_panel(PanelKind::Launcher);
                self.day_state = popups::State::default();
                // Read again each time, so edits made to the files elsewhere show (put together
                // with changes of ours not written yet, if any)
                self.send(Command::DayLoad(self.day_folder()));
                // The whole output below the bar, like the control centre: a click beside the card
                // closes it
                self.open_panel(PanelKind::Day, Layer::Top, Anchor::all(), (0, 0), (0, 0, 0, 0), KeyboardInteractivity::Exclusive, 0);
            }
        }
    }

    /// Closes the panel, writing what changed straight away.
    pub(super) fn close_day(&mut self) {
        self.close_panel(PanelKind::Day);
        self.save_day(true);
    }

    pub(super) fn day_changed(&mut self) {
        self.day_dirty = Some(Instant::now());
        self.day_shown();
    }

    fn day_shown(&mut self) {
        self.redraw_day();
        // The bar's day button counts what's left to do
        for bar in &mut self.bars {
            bar.surf.dirty = true;
        }
    }

    pub(super) fn redraw_day(&mut self) {
        if let Some(index) = self.panel_index(PanelKind::Day) {
            self.panels[index].surf.dirty = true;
        }
    }

    /// Writes the files once a change has settled (or now, with `now`). Nothing is written
    /// before they've been read, so an early keypress can't empty them; until then, and while
    /// another write is under way, the change waits.
    pub(super) fn save_day(&mut self, now: bool) {
        let Some(changed) = self.day_dirty else { return };
        if self.day_saving || !self.model.day.loaded || !now && changed.elapsed() < if self.day_failed { RETRY_AFTER } else { SAVE_AFTER } {
            return;
        }
        self.day_dirty = None;
        self.day_saving = true;
        self.send(Command::DaySave(self.day_folder(), Box::new(self.day_base.clone()), Box::new(self.model.day.clone())));
    }

    /// The files were read: what they say, with what was changed here since put into it.
    pub(super) fn day_read(&mut self, file: Day) {
        if file.loaded {
            let trouble = self.model.day.trouble.take().filter(|t| matches!(t, Trouble::Unsaved(_)));
            self.model.day = crate::day::merge(&self.day_base, &self.model.day, &file);
            self.model.day.trouble = trouble;
            self.day_base = file;
        } else {
            // What was there stays on show, and anything not written yet waits for them
            self.model.day.loaded = false;
            self.model.day.trouble = file.trouble;
            self.day_state.day_field = 0;
        }
        self.day_shown();
    }

    /// The files were written, or not: then the changes wait for another try, and you're told.
    pub(super) fn day_saved(&mut self, sent: &Day, written: Result<Day, String>) {
        self.day_saving = false;
        match written {
            Ok(file) => {
                // (the files may have turned unreadable just after)
                let trouble = self.model.day.trouble.take().filter(|t| matches!(t, Trouble::Unreadable(_)));
                let loaded = self.model.day.loaded;
                self.model.day = crate::day::merge(sent, &self.model.day, &file);
                (self.model.day.loaded, self.model.day.trouble) = (loaded, trouble);
                self.day_base = file;
                if std::mem::take(&mut self.day_failed) {
                    self.send(Command::Withdraw("day"));
                }
            }
            Err(why) => {
                self.day_dirty = Some(Instant::now());
                if !self.model.day.locked() {
                    self.model.day.trouble = Some(Trouble::Unsaved(why.clone()));
                }
                if !std::mem::replace(&mut self.day_failed, true) {
                    let body = trf("Your changes are kept here and tried again. {}", &[&why]);
                    self.send(Command::Notify(Note { summary: tr("Couldn't save your day").into(), body, icon: "dialog-warning".into(), urgency: 1, tag: "day" }));
                }
            }
        }
        self.day_shown();
    }

    pub(super) fn day_focus(&mut self, field: u8) {
        if self.model.day.locked() {
            return;
        }
        // Into the notes from elsewhere: the cursor at their end, where writing goes on
        if field == NOTES_FIELD && self.day_state.day_field != NOTES_FIELD {
            self.day_state.day_cursor = self.model.day.notes.len();
        }
        self.day_state.day_field = if self.day_state.day_field == field && field == TASK_FIELD { 0 } else { field };
        self.redraw_day();
    }

    pub(super) fn day_toggle(&mut self, index: usize) {
        if !self.model.day.locked()
            && let Some(task) = self.model.day.tasks.get_mut(index)
        {
            task.done = !task.done;
            self.day_changed();
        }
    }

    pub(super) fn day_remove(&mut self, index: usize) {
        if !self.model.day.locked() && index < self.model.day.tasks.len() {
            self.model.day.tasks.remove(index);
            self.day_changed();
        }
    }

    pub(super) fn day_clear_done(&mut self) {
        if self.model.day.locked() {
            return;
        }
        let before = self.model.day.tasks.len();
        self.model.day.tasks.retain(|task| !task.done);
        if self.model.day.tasks.len() != before {
            self.day_changed();
        }
    }

    pub(super) fn day_key(&mut self, event: &KeyEvent) {
        if self.model.day.locked() {
            // Nothing typed here could be kept: only Esc does anything
            if event.keysym == Keysym::Escape {
                self.close_day();
            }
            return;
        }
        let field = self.day_state.day_field;
        let ctrl = self.modifiers.ctrl;
        let plain = |text: &Option<String>| text.as_ref().filter(|t| !ctrl && !t.is_empty() && t.chars().all(|c| !c.is_control())).cloned();
        match event.keysym {
            // Esc lets go of a field first, then closes
            Keysym::Escape if field != 0 => self.day_state.day_field = 0,
            Keysym::Escape => return self.close_day(),
            Keysym::Tab if field == TASK_FIELD => self.day_focus(NOTES_FIELD),
            Keysym::Tab => self.day_state.day_field = TASK_FIELD,
            _ if field == TASK_FIELD => match event.keysym {
                Keysym::Return | Keysym::KP_Enter => {
                    let text = self.day_state.day_typed.trim().to_string();
                    if !text.is_empty() {
                        self.model.day.tasks.push(crate::day::Task { text, done: false });
                        self.day_state.day_typed.clear();
                        self.day_changed();
                    }
                }
                Keysym::BackSpace if ctrl => self.day_state.day_typed.clear(),
                Keysym::BackSpace => {
                    self.day_state.day_typed.pop();
                }
                _ => match plain(&event.utf8) {
                    Some(text) => self.day_state.day_typed.push_str(&text),
                    None => return,
                },
            },
            _ if field == NOTES_FIELD => {
                use crate::day::edit;
                let notes = &mut self.model.day.notes;
                let at = &mut self.day_state.day_cursor;
                *at = edit::fix(notes, *at);
                let changed = match event.keysym {
                    Keysym::Return | Keysym::KP_Enter => {
                        edit::insert(notes, at, "\n");
                        true
                    }
                    // A word at a time with Ctrl
                    Keysym::BackSpace if ctrl => edit::delete_word(notes, at),
                    Keysym::BackSpace => edit::backspace(notes, at),
                    Keysym::Delete | Keysym::KP_Delete => edit::delete(notes, *at),
                    Keysym::Left | Keysym::KP_Left => {
                        *at = if ctrl { edit::word_left(notes, *at) } else { edit::left(notes, *at) };
                        false
                    }
                    Keysym::Right | Keysym::KP_Right => {
                        *at = if ctrl { edit::word_right(notes, *at) } else { edit::right(notes, *at) };
                        false
                    }
                    Keysym::Up | Keysym::KP_Up => {
                        *at = edit::up(notes, *at);
                        false
                    }
                    Keysym::Down | Keysym::KP_Down => {
                        *at = edit::down(notes, *at);
                        false
                    }
                    Keysym::Home | Keysym::KP_Home => {
                        *at = if ctrl { 0 } else { edit::home(notes, *at) };
                        false
                    }
                    Keysym::End | Keysym::KP_End => {
                        *at = if ctrl { notes.len() } else { edit::end(notes, *at) };
                        false
                    }
                    _ => match plain(&event.utf8) {
                        Some(text) => {
                            edit::insert(notes, at, &text);
                            true
                        }
                        None => return,
                    },
                };
                if changed {
                    self.day_changed();
                }
            }
            // Nothing being typed: a letter starts a task
            _ => match plain(&event.utf8) {
                Some(text) => {
                    self.day_state.day_field = TASK_FIELD;
                    self.day_state.day_typed.push_str(&text);
                }
                None => return,
            },
        }
        self.redraw_day();
    }
}
