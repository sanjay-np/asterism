//! The wallpaper changer, as the app runs it: the picker panel, putting up a new picture (and
//! growing the colours from it, off this thread), and changing on its own every so often.

use super::*;
use crate::model::WallpaperRequest;
use crate::wallpapers::{self, Picker};
use smithay_client_toolkit::seat::keyboard::{KeyEvent, Keysym};

impl App {
    pub(super) fn wallpaper_request(&mut self, request: WallpaperRequest) {
        match request {
            WallpaperRequest::Picker(open) => self.toggle_wallpapers(open),
            WallpaperRequest::Step(step) => self.step_wallpaper(step),
            WallpaperRequest::Screen(output, path) => {
                let path = path.map(|p| config::expand_home(p.trim()));
                match path {
                    Some(path) if !path.is_file() => log::warn!("no picture at {}", path.display()),
                    path => self.set_screen_wallpaper(&output, path.as_deref()),
                }
            }
            WallpaperRequest::Set(path) => {
                let path = config::expand_home(path.trim());
                if path.is_file() {
                    self.set_shown_wallpaper(&path);
                } else {
                    log::warn!("no picture at {}", path.display());
                }
            }
        }
    }

    pub(super) fn toggle_wallpapers(&mut self, open: Option<bool>) {
        let showing = self.panel_index(PanelKind::Wallpapers).is_some();
        match (open, showing) {
            (Some(true), true) | (Some(false), false) => {}
            (_, true) => self.close_panel(PanelKind::Wallpapers),
            (_, false) => {
                self.close_menu();
                self.close_panel(PanelKind::Control);
                self.close_panel(PanelKind::Launcher);
                let mut picker = Picker::new(&self.config.wallpaper);
                picker.screens = self.wallpaper_outputs();
                if picker.screens.len() < 2 {
                    picker.screens.clear();
                }
                self.picker = Some(picker);
                // Like the launcher: the whole output, above everything, the keyboard its own
                self.open_panel(PanelKind::Wallpapers, Layer::Overlay, Anchor::all(), (0, 0), (0, 0, 0, 0), KeyboardInteractivity::Exclusive, -1);
            }
        }
    }

    /// The screens with a wallpaper of ours, by name.
    fn wallpaper_outputs(&self) -> Vec<String> {
        self.backdrops.iter().filter_map(|b| self.outputs.info(&b.output).and_then(|i| i.name)).collect()
    }

    /// The picker is gone: its thumbnails go too (they're on disk for next time).
    pub(super) fn forget_picker(&mut self) {
        self.picker = None;
        self.model.thumbnails.clear();
        self.requested.retain(|key| !key.starts_with("thumb:"));
        crate::images::give_back_memory();
    }

    /// Puts up the picker's picture with this index, and closes the picker.
    pub(super) fn choose_wallpaper(&mut self, index: usize) {
        let Some(path) = self.picker.as_ref().and_then(|p| p.list.get(index).cloned()) else { return };
        let screen = self.picker.as_ref().and_then(|p| p.screen.clone());
        self.close_panel(PanelKind::Wallpapers);
        self.put_wallpaper(&path, screen);
    }

    /// From the picker: on the screen it's set to, else on every screen (any screen's own
    /// picture gives way).
    fn put_wallpaper(&mut self, path: &std::path::Path, screen: Option<String>) {
        match screen {
            Some(name) => self.set_screen_wallpaper(&name, Some(path)),
            None => {
                self.set_wallpaper(path);
                if !self.config.wallpaper.screens.is_empty() {
                    self.set_setting(&["wallpaper".into(), "screens".into()], &crate::settings::Value::Remove);
                }
            }
        }
    }

    /// The main picture, so that it's seen: when every screen has one of its own, those give way.
    fn set_shown_wallpaper(&mut self, path: &std::path::Path) {
        if self.config.wallpaper.main_shows(&self.wallpaper_outputs()) {
            self.set_wallpaper(path);
        } else {
            self.put_wallpaper(path, None);
        }
    }

    /// A screen's own picture (written to `[wallpaper.screens]`), or (`None`) back to the main one.
    pub(super) fn set_screen_wallpaper(&mut self, output: &str, path: Option<&std::path::Path>) {
        log::info!("wallpaper on {output}: {}", path.map_or("the main one".into(), |p| p.display().to_string()));
        let value = path.map_or(crate::settings::Value::Remove, |p| crate::settings::Value::Str(p.display().to_string()));
        self.set_setting(&["wallpaper".into(), "screens".into(), output.to_string()], &value);
    }

    /// Another picture from the folder: the next, the previous, or (0) one at random. It
    /// changes the main picture, or each screen's own when no screen shows the main one.
    pub(super) fn step_wallpaper(&mut self, step: i32) {
        let folder = wallpapers::directory(&self.config.wallpaper);
        let picking = self.panel_index(PanelKind::Wallpapers).is_some();
        let outputs = self.wallpaper_outputs();
        if !picking && !self.config.wallpaper.main_shows(&outputs) {
            return self.step_own_wallpapers(&outputs, &wallpapers::list(&folder), step);
        }
        // Shuffle in the picker set to one screen changes that screen's
        let screen = self.picker.as_ref().filter(|_| picking).and_then(|p| p.screen.clone());
        let shown = screen.as_deref().map_or_else(|| self.config.wallpaper.image.clone(), |name| self.config.wallpaper.for_screen(name).image);
        let current = config::expand_home(shown.trim());
        match wallpapers::another(&wallpapers::list(&folder), &current, step) {
            Some(path) => {
                self.close_panel(PanelKind::Wallpapers);
                match screen {
                    Some(name) => self.set_screen_wallpaper(&name, Some(&path)),
                    None => self.set_shown_wallpaper(&path),
                }
            }
            None => log::info!("no other pictures in {}", folder.display()),
        }
    }

    /// Each screen's own picture gives way to another, written in one go.
    fn step_own_wallpapers(&mut self, outputs: &[String], list: &[std::path::PathBuf], step: i32) {
        let writes: Vec<_> = outputs
            .iter()
            .filter_map(|name| {
                let current = config::expand_home(self.config.wallpaper.for_screen(name).image.trim());
                let path = wallpapers::another(list, &current, step)?;
                log::info!("wallpaper on {name}: {}", path.display());
                Some((vec!["wallpaper".to_string(), "screens".to_string(), name.clone()], crate::settings::Value::Str(path.display().to_string())))
            })
            .collect();
        if !writes.is_empty() {
            self.wallpaper_changed = Instant::now();
            self.set_settings(&writes);
        }
    }

    /// The colours for the config as it is, without reading a picture here: an accent or no
    /// picture says them at once; the picture they grew from last keeps them; another one is
    /// read on the services thread, and they stay as they are until it's done
    /// (`wallpaper_palette`).
    pub(super) fn palette_now(&mut self) -> crate::palette::Palette {
        let wanted = crate::palette::picture_of(&self.config);
        if wanted.is_none() {
            self.grown_from = None;
            return crate::palette::for_config(&self.config);
        }
        if self.grown_from != wanted {
            self.grown_from = wanted;
            self.send(Command::WallpaperPalette(self.config.wallpaper.image.clone()));
        }
        self.theme.palette
    }

    /// Puts up a picture and remembers it. The wallpaper paints on its own thread; the colours
    /// follow once they've grown from it (also off this thread), unless the config fixes them.
    pub(super) fn set_wallpaper(&mut self, path: &std::path::Path) {
        let image = path.display().to_string();
        log::info!("wallpaper: {image}");
        wallpapers::remember(path, &self.config.wallpaper.configured);
        self.config.wallpaper.image = image;
        self.wallpaper_changed = Instant::now();
        self.palette_now();
        self.sync_backdrops();
    }

    /// The colours grown from a picture came back: on with them, if it's still the one up.
    pub(super) fn wallpaper_palette(&mut self, image: String, palette: crate::palette::Palette) {
        // (or an accent was set meanwhile, which wins)
        if image != self.config.wallpaper.image || self.grown_from.is_none() {
            return;
        }
        self.theme = Theme::with_scheme(&self.config, palette, self.light_wanted());
        self.repaint_everything();
        self.send_app_colors();
        self.sync_backdrops();
    }

    /// Colours live in the theme, not in the pieces: everything is painted again.
    pub(super) fn repaint_everything(&mut self) {
        self.own_icons();
        for bar in &mut self.bars {
            bar.surf.dirty = true;
            bar.surf.last = None;
        }
        for panel in &mut self.panels {
            panel.surf.dirty = true;
            panel.surf.last = None;
        }
        for edge in &mut self.edges {
            edge.surf.dirty = true;
        }
        // The widgets too: their colours aren't in what decides when they're drawn again
        for desk in &mut self.desks {
            desk.repaint();
        }
        if let Some(popup) = self.popup.as_mut() {
            popup.surf.dirty = true;
        }
    }

    /// Shows another folder's pictures from now on (the picker, the rotation): written to
    /// `[wallpaper] directory`, and remembered among the recent ones.
    pub(super) fn set_wallpaper_folder(&mut self, dir: &std::path::Path) {
        if !dir.is_dir() {
            return;
        }
        wallpapers::remember_folder(dir);
        if let Some(picker) = self.picker.as_mut() {
            picker.folders = false;
        }
        self.set_setting(&["wallpaper".to_string(), "directory".to_string()], &crate::settings::Value::Str(wallpapers::short(dir)));
    }

    /// The desktop's folder dialog, in place of the picker (which would cover it); the picker
    /// comes back when the dialog's answered.
    pub(super) fn choose_wallpaper_folder(&mut self) {
        let start = self.picker.as_ref().map(|p| p.folder.clone()).unwrap_or_else(|| wallpapers::directory(&self.config.wallpaper));
        let picking = self.panel_index(PanelKind::Wallpapers).is_some();
        let kept = self.picker.as_ref().filter(|_| picking).map(Picker::kept);
        self.close_panel(PanelKind::Wallpapers);
        self.folder_asked = Some(kept);
        self.send(Command::ChooseFolder(start));
    }

    pub(super) fn wallpaper_folder_chosen(&mut self, dir: Option<std::path::PathBuf>) {
        let Some(kept) = self.folder_asked.take() else { return };
        if let Some(dir) = &dir {
            self.set_wallpaper_folder(dir);
        }
        if let Some(kept) = kept {
            self.toggle_wallpapers(Some(true));
            if let Some(picker) = self.picker.as_mut() {
                picker.restore(kept);
            }
        }
    }

    /// Every `interval` minutes, another picture at random.
    pub(super) fn rotate_wallpaper(&mut self) {
        let minutes = self.config.wallpaper.interval;
        if minutes == 0 || self.wallpaper_changed.elapsed() < Duration::from_secs(minutes as u64 * 60) {
            return;
        }
        // Not while you're choosing one yourself, nor with a menu open (a screen's own picture
        // is written to the config, and reading that again closes it): a moment later
        if self.panel_index(PanelKind::Wallpapers).is_some() || self.popup.is_some() {
            return;
        }
        self.wallpaper_changed = Instant::now();
        self.step_wallpaper(0);
    }

    /// Typing finds pictures by name; the arrows, Tab and the page keys move through what's
    /// shown; Enter puts it up; Esc lets go of the words, then closes; Ctrl+R picks at random.
    pub(super) fn wallpapers_key(&mut self, event: &KeyEvent) {
        let ctrl = self.modifiers.ctrl;
        let Some(picker) = self.picker.as_mut() else { return };
        match event.keysym {
            Keysym::Escape if !picker.query.is_empty() => {
                picker.query.clear();
                picker.refilter();
            }
            Keysym::Escape => {
                self.close_panel(PanelKind::Wallpapers);
                return;
            }
            Keysym::Return | Keysym::KP_Enter => {
                let selected = picker.selected;
                if picker.shown().contains(&selected) {
                    self.choose_wallpaper(selected);
                }
                return;
            }
            Keysym::Left | Keysym::ISO_Left_Tab => picker.step(-1),
            Keysym::Right => picker.step(1),
            Keysym::Tab => picker.step(if self.modifiers.shift { -1 } else { 1 }),
            Keysym::Up => picker.step(-(picker.columns as i32)),
            Keysym::Down => picker.step(picker.columns as i32),
            Keysym::Page_Up => picker.step(-(picker.per_page as i32)),
            Keysym::Page_Down => picker.step(picker.per_page as i32),
            Keysym::Home => picker.jump_to_end(false),
            Keysym::End => picker.jump_to_end(true),
            Keysym::r | Keysym::R if ctrl => {
                self.step_wallpaper(0);
                return;
            }
            Keysym::BackSpace => picker.erase(ctrl),
            Keysym::u if ctrl => {
                picker.query.clear();
                picker.refilter();
            }
            _ => match &event.utf8 {
                Some(text) if !ctrl && !self.modifiers.alt => picker.type_text(text),
                _ => return,
            },
        }
        if let Some(index) = self.panel_index(PanelKind::Wallpapers) {
            self.panels[index].surf.dirty = true;
        }
    }
}
