//! The shell around the bar: the launcher, notification pop-ups and the volume/brightness level,
//! each a layer-shell panel of its own, and the requests keybinds send through `asterism msg`.

use crate::i18n::{tr, trf};
use super::*;
use crate::cards::{self, Level};
use crate::model::Request;
use crate::theme::Rgba;
use smithay_client_toolkit::seat::keyboard::{KeyEvent, Keysym};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum PanelKind {
    Launcher,
    Toasts,
    Osd,
    Control,
    Auth,
    Wallpapers,
    Shortcuts,
    Clipboard,
    Dashboard,
    Settings,
    Wifi,
    Pair,
    Overview,
    DeskMenu,
    Song,
    Day,
    Dock,
}

pub(super) struct Panel {
    /// Goes before the role (fields drop in order): its blur object first.
    pub blur: super::blur::Blur,
    pub surf: Surf,
    pub role: Role,
    pub kind: PanelKind,
    /// The size asked of the compositor, logical pixels (0 follows the output).
    pub want: (u32, u32),
}

/// What a panel is to the compositor: a layer of the shell, or a window like any app's.
pub(super) enum Role {
    Layer(LayerSurface),
    Window(smithay_client_toolkit::shell::xdg::window::Window),
}

impl Panel {
    pub fn is_layer(&self, layer: &LayerSurface) -> bool {
        matches!(&self.role, Role::Layer(l) if l == layer)
    }

    pub fn is_window(&self, window: &smithay_client_toolkit::shell::xdg::window::Window) -> bool {
        matches!(&self.role, Role::Window(w) if w == window)
    }
}

/// A notification showing as a pop-up, until when.
pub(super) struct Toast {
    pub id: u32,
    pub until: Option<Instant>,
}

/// The launcher's dimmed sky.
const SHADE: Rgba = Rgba { r: 0.02, g: 0.024, b: 0.055, a: 0.6 };

/// How much of the scheme's surface lies over a frosted full-screen panel: less than over a
/// plain one (0.9), or the blur hardly shows.
const FROSTED: f32 = 0.6;
/// How long the level stays after the last change.
const OSD_FOR: Duration = Duration::from_millis(1400);
/// How long a new song's card stays.
const SONG_FOR: Duration = Duration::from_millis(4500);

impl App {
    // ---------------------------------------------------------------- panels

    /// The output being worked on: the compositor says which, else the first bar's.
    pub(super) fn working_output(&self) -> Option<wl_output::WlOutput> {
        let focused = &self.model.compositor.focused_output;
        self.bars.iter().find(|b| &b.output_name == focused).or(self.bars.first()).map(|b| b.output.clone())
    }

    pub(super) fn panel_index(&self, kind: PanelKind) -> Option<usize> {
        self.panels.iter().position(|p| p.kind == kind)
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn open_panel(&mut self, kind: PanelKind, layer: Layer, anchor: Anchor, size: (u32, u32), margin: (i32, i32, i32, i32), keyboard: KeyboardInteractivity, exclusive: i32) {
        self.open_panel_on(None, kind, layer, anchor, size, margin, keyboard, exclusive);
    }

    /// A panel on this output (None: the one being worked on).
    #[allow(clippy::too_many_arguments)]
    pub(super) fn open_panel_on(&mut self, output: Option<wl_output::WlOutput>, kind: PanelKind, layer: Layer, anchor: Anchor, size: (u32, u32), margin: (i32, i32, i32, i32), keyboard: KeyboardInteractivity, exclusive: i32) {
        let Some(output) = output.or_else(|| self.working_output()) else { return };
        // Off a bar that hides, as if it kept its room (the dock goes to the screen's edge)
        let mut margin = margin;
        let edge = if self.theme.on_top { Anchor::TOP } else { Anchor::BOTTOM };
        if exclusive == 0 && kind != PanelKind::Dock && anchor.contains(edge) {
            let extra = self.bar_overlap() as i32;
            if self.theme.on_top { margin.0 += extra } else { margin.2 += extra }
        }
        let wl = self.compositor.create_surface(&self.qh);
        let mut surf = self.new_surf(wl.clone());
        if let Some(bar) = self.bars.iter().find(|b| b.output == output) {
            surf.scale120 = bar.surf.scale120;
            surf.int_scale = bar.surf.int_scale;
        }
        let namespace = match kind {
            PanelKind::Launcher => "asterism-launcher",
            PanelKind::Toasts => "asterism-notifications",
            PanelKind::Osd => "asterism-osd",
            PanelKind::Control => "asterism-control",
            PanelKind::Auth => "asterism-polkit",
            PanelKind::Wallpapers => "asterism-wallpapers",
            PanelKind::Shortcuts => "asterism-shortcuts",
            PanelKind::Clipboard => "asterism-clipboard",
            PanelKind::Dashboard => "asterism-dashboard",
            PanelKind::Settings => "asterism-settings",
            PanelKind::Wifi => "asterism-wifi",
            PanelKind::Pair => "asterism-pairing",
            PanelKind::Overview => "asterism-overview",
            PanelKind::DeskMenu => "asterism-desktop-menu",
            PanelKind::Song => "asterism-song",
            PanelKind::Day => "asterism-day",
            PanelKind::Dock => "asterism-dock",
        };
        let surface = self.layer_shell.create_layer_surface(&self.qh, wl, layer, Some(namespace), Some(&output));
        surface.set_anchor(anchor);
        surface.set_size(size.0, size.1);
        surface.set_margin(margin.0, margin.1, margin.2, margin.3);
        surface.set_keyboard_interactivity(keyboard);
        surface.set_exclusive_zone(exclusive);
        surface.commit();
        self.panels.push(Panel { blur: Default::default(), surf, role: Role::Layer(surface), kind, want: size });
    }

    /// A panel as an ordinary window: the compositor places it, sizes it and decorates it (or
    /// not) like any app's; `size` is what it starts at when the compositor leaves that to us.
    pub(super) fn open_window(&mut self, kind: PanelKind, title: &str, app_id: &str, size: (u32, u32), min: (u32, u32)) {
        use smithay_client_toolkit::shell::xdg::window::WindowDecorations;
        let wl = self.compositor.create_surface(&self.qh);
        let mut surf = self.new_surf(wl.clone());
        // The scale of the screen it most likely opens on, until the compositor says
        if let Some(output) = self.working_output()
            && let Some(bar) = self.bars.iter().find(|b| b.output == output)
        {
            surf.scale120 = bar.surf.scale120;
            surf.int_scale = bar.surf.int_scale;
        }
        let window = self.xdg.create_window(wl, WindowDecorations::RequestServer, &self.qh);
        window.set_title(title);
        window.set_app_id(app_id);
        window.set_min_size(Some(min));
        window.commit();
        self.panels.push(Panel { blur: Default::default(), surf, role: Role::Window(window), kind, want: size });
    }

    /// Lets the compositor move the window this press was on (its title area was held).
    pub(super) fn move_window(&mut self, serial: u32) {
        let Some(seat) = self.seat.clone() else { return };
        for panel in &self.panels {
            if let Role::Window(window) = &panel.role
                && panel.surf.pointer.is_some()
            {
                window.move_(&seat, serial);
            }
        }
    }

    /// The settings page follows the wheel.
    pub(super) fn scroll_settings(&mut self, pixels: f32) {
        let Some(settings) = self.settings.as_mut() else { return };
        let to = (settings.scroll + pixels).clamp(0.0, settings.max_scroll);
        if (to - settings.scroll).abs() > 0.1 {
            settings.scroll = to;
            if let Some(index) = self.panel_index(PanelKind::Settings) {
                self.panels[index].surf.dirty = true;
            }
        }
    }

    pub(super) fn close_panel(&mut self, kind: PanelKind) {
        self.fade_out(kind);
        for panel in self.panels.iter().filter(|p| p.kind == kind) {
            self.painter.forget_surface(panel.surf.id);
        }
        self.panels.retain(|p| p.kind != kind);
        if kind == PanelKind::Dock {
            self.dock.sensor = None;
            self.dock.reveal.on_sensor = false;
        }
        if kind == PanelKind::Control {
            self.control_state = popups::State::default();
            self.drag = None;
        }
        if kind == PanelKind::Toasts {
            self.toasts_hovered = false;
        }
        if kind == PanelKind::Wallpapers {
            self.forget_picker();
        }
        if kind == PanelKind::Shortcuts {
            self.sheet = None;
        }
        if kind == PanelKind::Clipboard {
            self.clip_picker = None;
        }
        if kind == PanelKind::Settings {
            self.settings = None;
        }
        if kind == PanelKind::Overview {
            self.overview = None;
        }
        if kind == PanelKind::Launcher {
            // Every app's icon was loaded for the grid: only those with windows open stay (the
            // overview and the bar's labels use them); the rest come back with the launcher
            let mut open: HashSet<String> = self.model.compositor.workspaces.iter().flat_map(|w| &w.windows).map(|w| w.app_id.clone()).collect();
            // and the shell's own, which is drawn, not loaded
            open.insert(crate::logo::SETTINGS_APP.to_string());
            // and the dock's
            if self.panel_index(PanelKind::Dock).is_some() {
                open.extend(self.dock_items().into_iter().map(|i| i.key));
            }
            self.model.app_icons.retain(|app, _| open.contains(app));
            self.requested.retain(|key| key.strip_prefix("icon:").is_none_or(|app| open.contains(app)));
            crate::images::give_back_memory();
        }
        if kind == PanelKind::DeskMenu {
            // The dock stays up while its menu is open; down again once it's gone
            if self.desk_menu.take().is_some_and(|m| m.widget.is_some_and(|w| w.starts_with("dock:"))) {
                self.dock_menu_closed();
            }
        }
        if kind == PanelKind::Song {
            self.watch_spectrum();
        }
        if kind == PanelKind::Dashboard && self.dashboard.take().is_some() {
            self.send(Command::WatchProcesses(false));
        }
    }

    /// Lets only these rectangles of a panel take the pointer (none: clicks go through).
    pub(super) fn panel_input(&self, index: usize, rects: &[(f32, f32, f32, f32)]) {
        let panel = &self.panels[index];
        let Some(wl) = &panel.surf.wl else { return };
        if let Ok(region) = Region::new(&self.compositor) {
            for &(x, y, w, h) in rects {
                region.add(x as i32, y as i32, w.ceil() as i32, h.ceil() as i32);
            }
            wl.set_input_region(Some(region.wl_region()));
        }
    }

    pub(super) fn draw_panel(&mut self, index: usize) {
        let kind = self.panels[index].kind;
        self.panels[index].surf.dirty = false;
        self.panels[index].surf.anim.begin();
        let (w, h) = (self.panels[index].surf.w, self.panels[index].surf.h);
        let m = POPUP_MARGIN;
        let (pieces, background, rise) = match kind {
            PanelKind::Launcher => {
                let mut view = crate::launcher::View {
                    theme: &self.theme,
                    text: &mut self.painter.text,
                    model: &self.model,
                    requested: &self.requested,
                    requests: Vec::new(),
                    w,
                    h,
                };
                let pieces = self.launcher.build(&mut view);
                for request in std::mem::take(&mut view.requests) {
                    if let Command::AppIcon(id) = &request {
                        self.requested.insert(format!("icon:{id}"));
                    }
                    self.send(request);
                }
                // The whole screen, the wallpaper only just showing through (frosted, more of it)
                (pieces, Some(self.theme.surface.alpha(if self.blurs(self.config.blur.launcher) { FROSTED } else { 0.9 })), -10.0)
            }
            PanelKind::Wifi => {
                let Some(pieces) = self.wifi_pieces(w, h) else { return };
                (pieces, Some(SHADE), -10.0)
            }
            PanelKind::Overview => {
                let Some(pieces) = self.overview_pieces(w, h) else { return };
                (pieces, Some(self.theme.surface.alpha(if self.blurs(self.config.blur.overview) { FROSTED } else { 0.93 })), -10.0)
            }
            PanelKind::DeskMenu => {
                let Some(pieces) = self.desk_menu_pieces(index, w, h) else { return };
                (pieces, None, -6.0)
            }
            PanelKind::Dock => (self.dock_pieces(index, w, h), None, 0.0),
            PanelKind::Song => {
                let Some(player) = self.model.media.player() else { return };
                let art = self.model.art.get(&player.art_url).cloned();
                if art.is_none() && !player.art_url.is_empty() && self.requested.insert(player.art_url.clone()) {
                    self.send(Command::FetchArt(player.art_url.clone()));
                }
                let player = player.clone();
                let mut pieces = cards::song(&self.theme, &mut self.painter.text, &player, art, &self.model.spectrum);
                for piece in &mut pieces {
                    piece.x += m;
                    piece.y += m;
                }
                (pieces, None, if self.theme.on_top { -10.0 } else { 10.0 })
            }
            PanelKind::Pair => {
                let Some((pairing, typed)) = self.pair.as_ref() else { return };
                (cards::pair_card(&self.theme, &mut self.painter.text, pairing, typed, w, h), Some(SHADE), -10.0)
            }
            PanelKind::Settings => {
                let Some(settings) = self.settings.as_mut() else { return };
                (settings.build(&self.config, &self.model, &self.theme, &mut self.painter.text, w, h), Some(self.theme.surface), 0.0)
            }
            PanelKind::Dashboard => {
                let Some(dashboard) = self.dashboard.as_ref() else { return };
                let surf = &self.panels[index].surf;
                let near = surf.hovered.clone().or_else(|| surf.focus.clone());
                (dashboard.build(&self.model, &self.theme, &mut self.painter.text, w, 8.0, near.as_deref()), None, if self.theme.on_top { -10.0 } else { 10.0 })
            }
            PanelKind::Clipboard => {
                let Some(picker) = self.clip_picker.as_mut() else { return };
                (picker.build(&self.model.clipboard, &self.theme, &mut self.painter.text, w, h), Some(SHADE), -10.0)
            }
            PanelKind::Shortcuts => {
                let Some(sheet) = self.sheet.as_ref() else { return };
                (sheet.build(&self.theme, &mut self.painter.text, w, h), Some(self.theme.surface.alpha(0.94)), -10.0)
            }
            PanelKind::Wallpapers => {
                let Some(picker) = self.picker.as_mut() else { return };
                // What's on the screen the choice goes to
                let shown = picker.screen.as_deref().map_or_else(|| self.config.wallpaper.image.clone(), |name| self.config.wallpaper.for_screen(name).image);
                let current = crate::config::expand_home(shown.trim());
                let mut view = crate::wallpapers::View {
                    theme: &self.theme,
                    text: &mut self.painter.text,
                    model: &self.model,
                    requested: &self.requested,
                    requests: Vec::new(),
                    current: &current,
                    settings: &self.config.wallpaper,
                    w,
                    h,
                };
                let pieces = picker.build(&mut view);
                for request in std::mem::take(&mut view.requests) {
                    if let Command::Thumbnail(path) = &request {
                        self.requested.insert(format!("thumb:{}", path.display()));
                    }
                    self.send(request);
                }
                (pieces, Some(self.theme.surface.alpha(if self.blurs(self.config.blur.wallpapers) { FROSTED } else { 0.92 })), -10.0)
            }
            PanelKind::Toasts => {
                let list: Vec<&Notification> = self.toasts.iter().filter_map(|toast| self.model.notifications.list.iter().find(|n| n.id == toast.id)).collect();
                let (_, _, mut pieces) = cards::toasts(&self.theme, &mut self.painter.text, &list);
                for piece in &mut pieces {
                    piece.x += m;
                    piece.y += m;
                }
                (pieces, None, if self.theme.on_top { -8.0 } else { 8.0 })
            }
            PanelKind::Auth => {
                let Some(request) = self.model.auth.clone() else { return };
                let pieces = cards::auth(&self.theme, &mut self.painter.text, &request, self.password.len(), w, h);
                (pieces, Some(SHADE), -10.0)
            }
            PanelKind::Control => {
                let mut anim = std::mem::replace(&mut self.panels[index].surf.anim, Animator::new());
                let mut ctx = popups::Ctx {
                    model: &self.model,
                    config: &self.config,
                    theme: &self.theme,
                    text: &mut self.painter.text,
                    anim: &mut anim,
                    state: &self.control_state,
                    now: chrono::Local::now(),
                    requests: Vec::new(),
                    requested: &self.requested,
                };
                let framed = self.theme.framed();
                let mut built = popups::control(&mut ctx, if framed { h } else { h - 24.0 });
                let requests = std::mem::take(&mut ctx.requests);
                self.panels[index].surf.anim = anim;
                for request in requests {
                    if let Command::FetchArt(url) = &request {
                        self.requested.insert(url.clone());
                    }
                    self.send(request);
                }
                // At the right edge, under the bar (the bar's space is already left out): with
                // the frame it runs the whole height, attached
                if framed {
                    built.stretch(h);
                }
                let (x0, y0) = if framed { (w - built.w, 0.0) } else { ((w - built.w - 12.0).round(), 10.0) };
                let mut pieces = built.pieces;
                for piece in &mut pieces {
                    piece.x += x0;
                    piece.y += y0;
                }
                (pieces, None, if framed { 0.0 } else if self.theme.on_top { -10.0 } else { 10.0 })
            }
            PanelKind::Day => {
                let mut anim = std::mem::replace(&mut self.panels[index].surf.anim, Animator::new());
                let mut ctx = popups::Ctx {
                    model: &self.model,
                    config: &self.config,
                    theme: &self.theme,
                    text: &mut self.painter.text,
                    anim: &mut anim,
                    state: &self.day_state,
                    now: chrono::Local::now(),
                    requests: Vec::new(),
                    requested: &self.requested,
                };
                let framed = self.theme.framed();
                let built = popups::day(&mut ctx, if framed { h } else { h - 24.0 });
                self.panels[index].surf.anim = anim;
                // In the middle, by the bar (under the clock, where it usually sits)
                let gap = if framed { 0.0 } else { 10.0 };
                let x0 = ((w - built.w) / 2.0).round();
                let y0 = if self.theme.on_top { gap } else { (h - built.h - gap).round() };
                let mut pieces = built.pieces;
                for piece in &mut pieces {
                    piece.x += x0;
                    piece.y += y0;
                }
                (pieces, None, if framed { 0.0 } else if self.theme.on_top { -10.0 } else { 10.0 })
            }
            PanelKind::Osd => {
                let Some(level) = self.osd.as_ref().map(|(level, _)| level.clone()) else { return };
                let mut pieces = cards::osd(&self.theme, &mut self.painter.text, &level);
                for piece in &mut pieces {
                    piece.x += m;
                    piece.y += m;
                }
                (pieces, None, 8.0)
            }
        };
        let wanted = self.panel_blur(kind, &pieces, w, h);
        // Cards over a blur are frosted glass
        let frosted = match kind {
            PanelKind::Control => self.blurs(self.config.blur.control),
            PanelKind::Toasts => self.blurs(self.config.blur.notifications),
            _ => false,
        };
        let frosted_theme = frosted.then(|| self.theme.frosted());
        let theme = frosted_theme.as_ref().unwrap_or(&self.theme);
        let panel = &mut self.panels[index];
        let blur_changed = match panel.surf.wl.clone() {
            Some(wl) => panel.blur.set(&wl, wanted, self.blur_effects.as_ref(), &self.compositor, &self.qh),
            None => false,
        };
        match render_panel(&mut panel.surf, pieces, &mut self.painter, theme, background, rise) {
            Some(damage) => present(&mut panel.surf, damage, &mut self.pool, &self.qh),
            None => {
                let Some(wl) = panel.surf.wl.clone() else { return };
                // Something on its way that looked the same this frame (a slide's first step
                // can round to the same pixels): ask for the next frame anyway, or nothing
                // would ever draw it, and the dock stayed up looking out while it was down
                if panel.surf.wants_frames {
                    wl.frame(&self.qh, FrameCallbackData(wl.clone()));
                    panel.surf.frame_pending = true;
                    wl.commit();
                } else if blur_changed {
                    // Only the blur changed: it takes a commit to count
                    wl.commit();
                }
            }
        }
    }

    // ---------------------------------------------------------------- launcher

    pub(super) fn toggle_shortcuts(&mut self, open: Option<bool>) {
        let showing = self.panel_index(PanelKind::Shortcuts).is_some();
        match (open, showing) {
            (Some(true), true) | (Some(false), false) => {}
            (_, true) => self.close_panel(PanelKind::Shortcuts),
            (_, false) => {
                self.close_menu();
                self.sheet = Some(crate::shortcuts::Sheet::new());
                self.open_panel(PanelKind::Shortcuts, Layer::Overlay, Anchor::all(), (0, 0), (0, 0, 0, 0), KeyboardInteractivity::Exclusive, -1);
            }
        }
    }

    /// The keys of a panel that has none of its own (the control centre, the dashboard, the
    /// desktop's menu): arrows to the nearest thing that way, Tab along, Enter or Space to
    /// press it, left and right on a slider to move it, Esc to close.
    fn panel_keys(&mut self, kind: PanelKind, event: &KeyEvent) {
        use crate::ui::Toward;
        let Some(index) = self.panel_index(kind) else { return };
        let toward = match event.keysym {
            Keysym::Escape => return self.close_panel(kind),
            Keysym::Up => Some(Toward::Up),
            Keysym::Down => Some(Toward::Down),
            Keysym::Left => Some(Toward::Left),
            Keysym::Right => Some(Toward::Right),
            Keysym::Tab if self.modifiers.shift => Some(Toward::Previous),
            Keysym::Tab => Some(Toward::Next),
            Keysym::ISO_Left_Tab => Some(Toward::Previous),
            Keysym::Return | Keysym::KP_Enter | Keysym::space => None,
            _ => return,
        };
        let surf = &self.panels[index].surf;
        let focused = surf.focus.as_ref().and_then(|k| surf.pieces.iter().find(|p| &p.key == k)).cloned();
        match toward {
            Some(way @ (Toward::Left | Toward::Right)) if focused.as_ref().is_some_and(|p| p.actions.drag.is_some()) => {
                let (slider, max) = focused.and_then(|p| p.actions.drag).expect("checked");
                self.nudge(slider, max, way == Toward::Right);
            }
            Some(way) => {
                let next = crate::ui::next_focus(&surf.pieces, surf.focus.as_deref(), way);
                if let Some(next) = next {
                    let surf = &mut self.panels[index].surf;
                    surf.focus = Some(next);
                    surf.dirty = true;
                }
            }
            None => match focused.and_then(|p| p.actions.left.clone()) {
                Some(action) => self.act(action, None, 0),
                None if self.panels[index].surf.focus.is_none() => {
                    let surf = &mut self.panels[index].surf;
                    surf.focus = crate::ui::next_focus(&surf.pieces, None, Toward::Next);
                    surf.dirty = true;
                }
                None => {}
            },
        }
    }

    /// Typing narrows the sheet; Backspace widens it; Esc closes it.
    fn shortcuts_key(&mut self, event: &KeyEvent) {
        let Some(sheet) = self.sheet.as_mut() else { return };
        match event.keysym {
            Keysym::Escape => {
                self.close_panel(PanelKind::Shortcuts);
                return;
            }
            Keysym::BackSpace => {
                sheet.query.pop();
            }
            _ => match &event.utf8 {
                Some(text) if !self.modifiers.ctrl && !self.modifiers.alt && text.chars().all(|c| !c.is_control()) => sheet.query.push_str(text),
                _ => return,
            },
        }
        if let Some(index) = self.panel_index(PanelKind::Shortcuts) {
            self.panels[index].surf.dirty = true;
        }
    }

    pub(super) fn toggle_launcher(&mut self, open: Option<bool>) {
        let showing = self.panel_index(PanelKind::Launcher).is_some();
        match (open, showing) {
            (Some(true), true) | (Some(false), false) => {}
            (_, true) => self.close_panel(PanelKind::Launcher),
            (_, false) => {
                self.close_menu();
                self.launcher.windows = crate::launcher::open_windows(&self.model);
                self.launcher.open();
                // The whole output, dimmed, above everything; the keyboard all its own
                self.open_panel(PanelKind::Launcher, Layer::Overlay, Anchor::all(), (0, 0), (0, 0, 0, 0), KeyboardInteractivity::Exclusive, -1);
            }
        }
    }

    // ---------------------------------------------------------------- authentication

    /// Polkit's request came, changed or went: the dialog follows it.
    pub(super) fn sync_auth(&mut self) {
        match self.model.auth.as_ref().map(|r| r.cookie.clone()) {
            Some(cookie) => {
                if self.auth_cookie.as_ref() != Some(&cookie) {
                    // A new request starts with an empty field
                    self.password.clear();
                    self.auth_cookie = Some(cookie);
                }
                if self.panel_index(PanelKind::Auth).is_none() {
                    self.close_menu();
                    self.close_panel(PanelKind::Launcher);
                    self.close_panel(PanelKind::Control);
                    // Above everything, the keyboard all its own
                    self.open_panel(PanelKind::Auth, Layer::Overlay, Anchor::all(), (0, 0), (0, 0, 0, 0), KeyboardInteractivity::Exclusive, -1);
                }
                if let Some(index) = self.panel_index(PanelKind::Auth) {
                    self.panels[index].surf.dirty = true;
                }
            }
            None => {
                self.password.clear();
                self.auth_cookie = None;
                self.close_panel(PanelKind::Auth);
            }
        }
    }

    pub(super) fn auth_submit(&mut self) {
        let Some(request) = self.model.auth.as_ref() else { return };
        if request.busy || self.password.is_empty() {
            return;
        }
        let cookie = request.cookie.clone();
        let password = self.password.take();
        self.send(Command::AuthRespond(cookie, password));
    }

    pub(super) fn auth_cancel(&mut self) {
        if let Some(request) = self.model.auth.as_ref() {
            self.send(Command::AuthCancel(request.cookie.clone()));
        }
        self.password.clear();
    }

    fn auth_key(&mut self, event: &KeyEvent) {
        let busy = self.model.auth.as_ref().is_some_and(|r| r.busy);
        let ctrl = self.modifiers.ctrl;
        match event.keysym {
            Keysym::Escape => self.auth_cancel(),
            Keysym::Return | Keysym::KP_Enter => self.auth_submit(),
            _ if busy => return,
            Keysym::BackSpace if ctrl => self.password.clear(),
            Keysym::BackSpace => self.password.pop(),
            Keysym::u if ctrl => self.password.clear(),
            _ => match &event.utf8 {
                Some(text) if !ctrl && !self.modifiers.alt && !text.chars().any(char::is_control) => self.password.push(text),
                _ => return,
            },
        }
        if let Some(index) = self.panel_index(PanelKind::Auth) {
            self.panels[index].surf.dirty = true;
        }
    }

    // ---------------------------------------------------------------- control centre

    pub(super) fn toggle_settings(&mut self, open: Option<bool>) {
        let showing = self.panel_index(PanelKind::Settings).is_some();
        match (open, showing) {
            (Some(true), true) | (Some(false), false) => {}
            (_, true) => self.close_panel(PanelKind::Settings),
            (_, false) => {
                self.close_menu();
                self.close_panel(PanelKind::Control);
                let mut settings = crate::settings::Settings::new();
                settings.arranging = self.bar_arrange.mode;
                self.settings = Some(settings);
                // A window like any app's: tiled, moved and closed the compositor's way
                self.open_window(PanelKind::Settings, "Settings", "asterism-settings", (1000, 720), (720, 480));
            }
        }
    }

    /// Writes a setting to the config, then reads the config again so it shows at once.
    pub(super) fn set_setting(&mut self, keys: &[String], value: &crate::settings::Value) {
        self.set_settings(&[(keys.to_vec(), value.clone())]);
    }

    /// Several settings in one write, and one reload after.
    pub(super) fn set_settings(&mut self, writes: &[(Vec<String>, crate::settings::Value)]) {
        match crate::settings::write_all(&self.config_path, writes) {
            Ok(()) => {
                self.reload();
                self.config_stamp = stamp(&self.config_path);
            }
            Err(error) => {
                let keys: Vec<String> = writes.iter().map(|(keys, _)| keys.join(".")).collect();
                log::warn!("couldn't save {}: {error}", keys.join(", "));
                self.send(Command::Notify(crate::model::Note { summary: tr("Couldn't save that setting").into(), body: format!("{error}"), ..Default::default() }));
            }
        }
        if let Some(index) = self.panel_index(PanelKind::Settings) {
            // Colours may have changed with it, and they aren't in the pieces' hashes
            self.panels[index].surf.dirty = true;
            self.panels[index].surf.last = None;
        }
    }

    /// Bar › Arrangement: the item picked to move.
    pub(super) fn settings_bar_pick(&mut self, item: Option<String>) {
        if let Some(settings) = self.settings.as_mut() {
            settings.bar = item;
        }
        if let Some(index) = self.panel_index(PanelKind::Settings) {
            self.panels[index].surf.dirty = true;
        }
    }

    /// Moves one of the bar's items (the three parts written together), or takes the parts out
    /// of the file for the usual arrangement.
    pub(super) fn arrange_bar(&mut self, how: &crate::settings::BarMove) {
        use crate::settings::{BAR_PARTS, BarMove, Value};
        let key = |part: &str| vec!["layout".to_string(), part.to_string()];
        if *how == BarMove::Usual {
            let writes: Vec<_> = BAR_PARTS.iter().map(|part| (key(part), Value::Remove)).collect();
            return self.set_settings(&writes);
        }
        let l = &self.config.layout;
        let Some(next) = crate::settings::arrange_bar([&l.left, &l.center, &l.right], how) else { return };
        let writes: Vec<_> = BAR_PARTS.iter().zip(next).map(|(part, list)| (key(part), Value::List(list))).collect();
        self.set_settings(&writes);
    }

    /// Ctrl+W or Ctrl+Q closes; arrows go through the pages, Page Up and Down scroll one;
    /// typing goes to the value being edited (Esc lets it be).
    fn settings_key(&mut self, event: &KeyEvent) {
        if self.modifiers.ctrl && matches!(event.keysym, Keysym::w | Keysym::q) {
            return self.close_panel(PanelKind::Settings);
        }
        match event.keysym {
            Keysym::Page_Up => return self.scroll_settings(-240.0),
            Keysym::Page_Down => return self.scroll_settings(240.0),
            _ => {}
        }
        let Some(settings) = self.settings.as_mut() else { return };
        match (&mut settings.editing, event.keysym) {
            // Typing, not into a value: the search
            (None, Keysym::BackSpace) if !settings.query.is_empty() => {
                settings.query.pop();
                settings.scroll = 0.0;
            }
            (None, Keysym::Escape) if !settings.query.is_empty() => {
                settings.query.clear();
                settings.scroll = 0.0;
            }
            (None, _) if event.utf8.as_ref().is_some_and(|t| !t.is_empty() && !t.chars().any(char::is_control)) && !self.modifiers.ctrl && !self.modifiers.alt => {
                if let Some(typed) = &event.utf8 {
                    settings.query.push_str(typed);
                }
                settings.scroll = 0.0;
            }
            (None, Keysym::Up) => {
                settings.page = settings.page.saturating_sub(1);
                settings.scroll = 0.0;
            }
            (None, Keysym::Down) => {
                settings.page = (settings.page + 1).min(crate::settings::PAGES.len() - 1);
                settings.scroll = 0.0;
            }
            (None, _) => return,
            (Some(_), Keysym::Escape) => settings.editing = None,
            (Some(_), Keysym::Return | Keysym::KP_Enter) => {
                if let Some((keys, typed)) = settings.editing.take() {
                    let value = if typed.trim().is_empty() { crate::settings::Value::Remove } else { crate::settings::Value::Str(typed.trim().to_string()) };
                    return self.set_setting(&keys, &value);
                }
            }
            (Some((_, typed)), Keysym::BackSpace) => {
                typed.pop();
            }
            (Some((_, typed)), _) => match &event.utf8 {
                Some(text) if !self.modifiers.ctrl && text.chars().all(|c| !c.is_control()) => typed.push_str(text),
                _ => return,
            },
        }
        if let Some(index) = self.panel_index(PanelKind::Settings) {
            self.panels[index].surf.dirty = true;
        }
    }

    pub(super) fn toggle_dashboard(&mut self, open: Option<bool>) {
        let showing = self.panel_index(PanelKind::Dashboard).is_some();
        match (open, showing) {
            (Some(true), true) | (Some(false), false) => {}
            (_, true) => self.close_panel(PanelKind::Dashboard),
            (_, false) => {
                self.close_menu();
                self.close_panel(PanelKind::Control);
                self.dashboard = Some(crate::dashboard::Dashboard::new());
                self.send(Command::WatchProcesses(true));
                self.open_panel(PanelKind::Dashboard, Layer::Top, Anchor::all(), (0, 0), (0, 0, 0, 0), KeyboardInteractivity::Exclusive, 0);
            }
        }
    }

    pub(super) fn toggle_control(&mut self, open: Option<bool>) {
        let showing = self.panel_index(PanelKind::Control).is_some();
        match (open, showing) {
            (Some(true), true) | (Some(false), false) => {}
            (_, true) => self.close_panel(PanelKind::Control),
            (_, false) => {
                self.close_menu();
                self.close_panel(PanelKind::Launcher);
                if self.panel_index(PanelKind::Day).is_some() {
                    self.close_day();
                }
                self.control_state = popups::State::default();
                // The whole output below the bar: a click beside the card closes it
                self.open_panel(PanelKind::Control, Layer::Top, Anchor::all(), (0, 0), (0, 0, 0, 0), KeyboardInteractivity::Exclusive, 0);
            }
        }
    }

    pub(super) fn launch(&mut self, index: usize) {
        let terminal = self.config.launcher.terminal.clone();
        let search = self.config.launcher.search.clone();
        if self.launcher.activate(index, &terminal, &search) {
            self.close_panel(PanelKind::Launcher);
        }
        if let Some(id) = self.launcher.focus.take() {
            self.send(Command::FocusWindow(id));
        }
    }

    fn launcher_key(&mut self, event: &KeyEvent) {
        let ctrl = self.modifiers.ctrl;
        match event.keysym {
            Keysym::Escape => {
                self.close_panel(PanelKind::Launcher);
                return;
            }
            Keysym::Return | Keysym::KP_Enter => {
                let selected = self.launcher.selected;
                self.launch(selected);
                return;
            }
            // Round the grid: a column or a row at a time, or a page
            Keysym::Left | Keysym::ISO_Left_Tab => self.launcher.step(-1),
            Keysym::Right => self.launcher.step(1),
            Keysym::Tab => self.launcher.step(if self.modifiers.shift { -1 } else { 1 }),
            Keysym::Up => self.launcher.step(-(self.launcher.columns as i32)),
            Keysym::Down => self.launcher.step(self.launcher.columns as i32),
            Keysym::Page_Up => self.launcher.step(-(self.launcher.per_page as i32)),
            Keysym::Page_Down => self.launcher.step(self.launcher.per_page as i32),
            Keysym::BackSpace => self.launcher.erase(ctrl),
            Keysym::u if ctrl => self.launcher.clear(),
            Keysym::w if ctrl => self.launcher.erase(true),
            _ => match &event.utf8 {
                Some(text) if !ctrl && !self.modifiers.alt => self.launcher.type_text(text),
                _ => return,
            },
        }
        if let Some(index) = self.panel_index(PanelKind::Launcher) {
            self.panels[index].surf.dirty = true;
        }
    }

    /// A key, from whichever of the shell's surfaces has the keyboard.
    pub(super) fn key_event(&mut self, event: &KeyEvent) {
        if self.panel_index(PanelKind::Auth).is_some() {
            self.auth_key(event);
            return;
        }
        if self.panel_index(PanelKind::Pair).is_some() {
            self.pair_key(event);
            return;
        }
        // The settings window only hears keys while it has them, like any window
        let on = self.keyboard_on.clone();
        let on = |surf: &Surf| on.as_ref().is_some_and(|wl| surf.is(wl));
        if self.panel_index(PanelKind::Settings).is_some_and(|i| on(&self.panels[i].surf)) {
            self.settings_key(event);
            return;
        }
        if self.desk_edit && self.desks.iter().any(|d| d.surfs().any(on)) {
            self.desk_key(event);
            return;
        }
        if self.panel_index(PanelKind::Overview).is_some() {
            self.overview_key(event);
            return;
        }
        if self.panel_index(PanelKind::Wifi).is_some() {
            self.wifi_key(event);
            return;
        }
        if self.panel_index(PanelKind::Launcher).is_some() {
            self.launcher_key(event);
            return;
        }
        if self.panel_index(PanelKind::Wallpapers).is_some() {
            self.wallpapers_key(event);
            return;
        }
        if self.panel_index(PanelKind::Shortcuts).is_some() {
            self.shortcuts_key(event);
            return;
        }
        if self.panel_index(PanelKind::Clipboard).is_some() {
            self.clipboard_key(event);
            return;
        }
        if self.panel_index(PanelKind::DeskMenu).is_some() {
            return self.panel_keys(PanelKind::DeskMenu, event);
        }
        if self.panel_index(PanelKind::Control).is_some() {
            return self.panel_keys(PanelKind::Control, event);
        }
        if self.panel_index(PanelKind::Day).is_some() {
            self.day_key(event);
            return;
        }
        if self.panel_index(PanelKind::Dashboard).is_some() {
            return self.panel_keys(PanelKind::Dashboard, event);
        }
        if self.popup.is_none() {
            return;
        }
        let code = match event.keysym {
            Keysym::Escape => key::ESC,
            Keysym::BackSpace => key::BACKSPACE,
            Keysym::Tab => key::TAB,
            Keysym::ISO_Left_Tab => {
                self.shift = true;
                key::TAB
            }
            Keysym::Return => key::ENTER,
            Keysym::KP_Enter => key::KP_ENTER,
            Keysym::space => key::SPACE,
            Keysym::Home => key::HOME,
            Keysym::End => key::END,
            Keysym::Up => key::UP,
            Keysym::Down => key::DOWN,
            Keysym::Left => key::LEFT,
            Keysym::Right => key::RIGHT,
            Keysym::Page_Up => key::PAGE_UP,
            Keysym::Page_Down => key::PAGE_DOWN,
            _ => return,
        };
        self.key(code);
    }

    // ---------------------------------------------------------------- notifications

    /// A notification arrived (or was replaced): it pops up, unless it's quiet time.
    pub(super) fn toast(&mut self, id: u32) {
        let Some(n) = self.model.notifications.list.iter().find(|n| n.id == id) else { return };
        for shown in &mut self.pets {
            shown.pet.notice();
        }
        if self.model.notifications.quiet && n.urgency < 2 {
            return;
        }
        let timeout = match n.timeout {
            0 => None,
            t if t > 0 => Some(Duration::from_millis(t as u64)),
            _ if n.urgency >= 2 => None,
            _ => Some(Duration::from_secs(self.config.notifications.timeout.max(1) as u64)),
        };
        self.toasts.retain(|t| t.id != id);
        self.toasts.insert(0, Toast { id, until: timeout.map(|d| Instant::now() + d) });
        // Too many: the oldest leave
        while self.toasts.len() > self.config.notifications.max_popups.max(1) {
            if let Some(old) = self.toasts.pop() {
                self.send(Command::NotificationExpired(old.id));
            }
        }
        self.sync_toasts();
    }

    pub(super) fn hide_toast(&mut self, id: u32) {
        let before = self.toasts.len();
        self.toasts.retain(|t| t.id != id);
        if self.toasts.len() != before {
            self.sync_toasts();
        }
    }

    /// Once a second: pop-ups whose time is up go, unless the pointer is on them.
    pub(super) fn expire_toasts(&mut self) {
        if self.toasts_hovered {
            // Their time starts again from the moment the pointer leaves
            let fresh = Instant::now() + Duration::from_secs(2);
            for toast in &mut self.toasts {
                if let Some(until) = &mut toast.until {
                    *until = (*until).max(fresh);
                }
            }
            return;
        }
        let now = Instant::now();
        let gone: Vec<u32> = self.toasts.iter().filter(|t| t.until.is_some_and(|u| u <= now)).map(|t| t.id).collect();
        if gone.is_empty() {
            return;
        }
        self.toasts.retain(|t| !gone.contains(&t.id));
        for id in gone {
            self.send(Command::NotificationExpired(id));
        }
        self.sync_toasts();
    }

    /// Opens, resizes or closes the pop-up column to fit what shows.
    pub(super) fn sync_toasts(&mut self) {
        // Ones the app or the centre closed don't pop up any more
        let list = &self.model.notifications.list;
        self.toasts.retain(|t| list.iter().any(|n| n.id == t.id));
        if self.toasts.is_empty() {
            self.close_panel(PanelKind::Toasts);
            return;
        }
        let shown: Vec<&Notification> = self.toasts.iter().filter_map(|t| list.iter().find(|n| n.id == t.id)).collect();
        let (w, h, _) = cards::toasts(&self.theme, &mut self.painter.text, &shown);
        let m = POPUP_MARGIN;
        let size = ((w + m * 2.0).ceil() as u32, (h + m * 2.0).ceil() as u32);
        let index = match self.panel_index(PanelKind::Toasts) {
            Some(index) => index,
            None => {
                let anchor = if self.theme.on_top { Anchor::TOP | Anchor::RIGHT } else { Anchor::BOTTOM | Anchor::RIGHT };
                self.open_panel(PanelKind::Toasts, Layer::Top, anchor, size, (0, 0, 0, 0), KeyboardInteractivity::None, 0);
                match self.panel_index(PanelKind::Toasts) {
                    Some(index) => index,
                    None => return,
                }
            }
        };
        let panel = &mut self.panels[index];
        if panel.want != size {
            panel.want = size;
            if let Role::Layer(layer) = &panel.role {
                layer.set_size(size.0, size.1);
                layer.commit();
            }
        }
        panel.surf.dirty = true;
        self.panel_input(index, &[(m, m, w, h)]);
    }

    // ---------------------------------------------------------------- the level

    pub(super) fn show_osd(&mut self, level: Level) {
        self.osd_generation += 1;
        let generation = self.osd_generation;
        self.osd = Some((level, generation));
        let m = POPUP_MARGIN;
        let index = match self.panel_index(PanelKind::Osd) {
            Some(index) => index,
            None => {
                let size = ((cards::OSD_WIDTH + m * 2.0) as u32, (cards::OSD_HEIGHT + m * 2.0) as u32);
                let anchor = if self.theme.on_top { Anchor::BOTTOM } else { Anchor::TOP };
                self.open_panel(PanelKind::Osd, Layer::Overlay, anchor, size, (64, 0, 64, 0), KeyboardInteractivity::None, 0);
                match self.panel_index(PanelKind::Osd) {
                    Some(index) => index,
                    None => return,
                }
            }
        };
        // Clicks go straight through it
        self.panel_input(index, &[]);
        self.panels[index].surf.dirty = true;
        let _ = self.handle.insert_source(Timer::from_duration(OSD_FOR), move |_, _, app| {
            if app.osd.as_ref().is_some_and(|(_, g)| *g == generation) {
                app.osd = None;
                app.close_panel(PanelKind::Osd);
            }
            TimeoutAction::Drop
        });
    }

    /// A new song: its card for a few seconds, under the bar in the middle; clicks go through.
    pub(super) fn show_song(&mut self) {
        self.song_generation += 1;
        let generation = self.song_generation;
        let m = POPUP_MARGIN;
        let size = ((cards::SONG_WIDTH + m * 2.0) as u32, (cards::SONG_HEIGHT + m * 2.0) as u32);
        let index = match self.panel_index(PanelKind::Song) {
            Some(index) => index,
            None => {
                let anchor = if self.theme.on_top { Anchor::TOP } else { Anchor::BOTTOM };
                // Exclusive zone 0: the compositor keeps it clear of the bar
                self.open_panel(PanelKind::Song, Layer::Overlay, anchor, size, (0, 0, 0, 0), KeyboardInteractivity::None, 0);
                match self.panel_index(PanelKind::Song) {
                    Some(index) => index,
                    None => return,
                }
            }
        };
        self.panel_input(index, &[]);
        self.panels[index].surf.dirty = true;
        self.watch_spectrum();
        let _ = self.handle.insert_source(Timer::from_duration(SONG_FOR), move |_, _, app| {
            if app.song_generation == generation {
                app.close_panel(PanelKind::Song);
            }
            TimeoutAction::Drop
        });
    }

    /// The song playing changed: its card shows, unless the music's own menu is open, the
    /// shell just started, or it's turned off.
    pub(super) fn notice_song(&mut self) {
        let track = self.model.media.player().filter(|p| p.playing && !p.title.is_empty()).map(|p| format!("{}\u{1f}{}\u{1f}{}", p.bus, p.artist, p.title));
        let Some(track) = track else { return };
        if self.last_track.as_ref() == Some(&track) {
            return;
        }
        let fresh = self.last_track.is_some() || self.started.elapsed() > Duration::from_secs(5);
        self.last_track = Some(track);
        let media_open = self.popup.as_ref().is_some_and(|p| p.kind == Kind::Media);
        if fresh && self.config.song_popup && !media_open && self.panel_index(PanelKind::Control).is_none() {
            self.show_song();
        }
    }

    /// The model is about to change: changes made outside the shell show the level.
    pub(super) fn notice(&mut self, update: &Update) {
        // A Bluetooth device running low: said once, until it's been charged again
        if let Update::Bluetooth(bluetooth) = update {
            let low = self.config.notifications.battery_low as i32;
            for device in bluetooth.devices.iter().filter(|d| d.connected && d.battery >= 0) {
                // 0 turns the warnings off, as it does the laptop's
                if low > 0 && device.battery <= low && self.bt_warned.insert(device.path.clone()) {
                    self.send(Command::Notify(crate::model::Note { summary: trf("{} is running low", &[&device.name]), body: trf("{}% left", &[&device.battery]), icon: "bluetooth".into(), ..Default::default() }));
                } else if device.battery > low + 10 {
                    self.bt_warned.remove(&device.path);
                }
            }
        }
        let menu = self.popup.as_ref().map(|p| p.kind.clone());
        match update {
            Update::Audio(audio) => {
                let old = &self.model.audio;
                if old.available && audio.available && (old.volume != audio.volume || old.muted != audio.muted) && menu != Some(Kind::Sound) {
                    self.show_osd(Level::Volume { value: audio.volume, muted: audio.muted });
                }
            }
            Update::Battery(battery) => {
                // Low, critical, full: each said once, and taken back once it no longer holds
                let s = &self.config.notifications;
                let news = self.battery_watch.news(&self.model.battery, battery, s.battery_low, s.battery_critical, s.battery_full);
                let left = crate::popups::battery_line(battery);
                for news in news {
                    use crate::power::BatteryNews;
                    let note = |summary: &str, body: String, icon: &str, urgency: u8| crate::model::Note { summary: summary.into(), body, icon: icon.into(), urgency, tag: "battery" };
                    self.send(match news {
                        BatteryNews::Critical => Command::Notify(note(tr("Battery critically low"), trf("{}. Plug in now, or save your work.", &[&left]), "battery-caution", 2)),
                        BatteryNews::Low => Command::Notify(note(tr("Battery low"), trf("{}. Plug in soon.", &[&left]), "battery-low", 1)),
                        BatteryNews::Full => Command::Notify(note(tr("Battery full"), tr("Charged. You can unplug it.").into(), "battery-full-charged", 1)),
                        BatteryNews::Withdraw => Command::Withdraw("battery"),
                    });
                }
            }
            Update::Brightness(brightness) => {
                let old = &self.model.brightness;
                // Dimming while you're away, and coming back, aren't news
                if old.available && brightness.available && !old.dimmed && !brightness.dimmed && (old.value - brightness.value).abs() > 0.004 {
                    self.show_osd(Level::Brightness(brightness.value));
                }
            }
            Update::Compositor(state) => {
                let old = &self.model.compositor;
                if old.layouts.len() > 1 && state.layouts == old.layouts && state.layout != old.layout {
                    let name = state.layout_names.get(state.layout).cloned().unwrap_or_default();
                    self.show_osd(Level::Layout(name));
                }
            }
            _ => {}
        }
    }

    // ---------------------------------------------------------------- requests

    pub(super) fn request(&mut self, request: Request) {
        match request {
            Request::Launcher(open) => self.toggle_launcher(open),
            Request::Wallpaper(request) => self.wallpaper_request(request),
            Request::Timer(action) => self.timer_action(action),
            Request::NightLight(on) => self.toggle_night_light(on),
            Request::Shortcuts(open) => self.toggle_shortcuts(open),
            Request::Clipboard(open) => self.toggle_clipboard(open),
            Request::Screenshot(kind) => self.send(Command::Screenshot(kind)),
            Request::ScreenText => self.send(Command::ScreenText),
            Request::Lock => self.start_lock(),
            Request::PowerButton => self.power_button(),
            Request::Dashboard(open) => self.toggle_dashboard(open),
            Request::Settings(open) => self.toggle_settings(open),
            Request::Overview(open) => self.toggle_overview(open),
            Request::Widgets(on) => self.edit_widgets(on),
            Request::Pet(what) => match what.as_str() {
                "feed" => self.pet_feed(),
                "play" => self.pet_play(),
                "yarn" => self.pet_yarn(),
                "bed" => self.pet_bed(true),
                "nobed" => self.pet_bed(false),
                "next" => self.pet_action(0, true),
                "away" => self.pet_action(0, false),
                "add" => self.pet_add(""),
                other => match other.split_once(' ') {
                    Some(("add", entry)) => self.pet_add(entry),
                    Some((n, what)) => {
                        if let Ok(n) = n.parse::<usize>() {
                            self.pet_action(n.saturating_sub(1), what == "next");
                        }
                    }
                    None => {}
                },
            },
            Request::Record { audio } => self.send(if self.model.recording.is_some() { Command::RecordStop } else { Command::RecordStart { audio } }),
            Request::Control(open) => self.toggle_control(open),
            Request::Day(open) => self.toggle_day(open),
            Request::Dock(show) => self.toggle_dock(show),
            Request::Sky(what) => self.sky_request(&what),
            Request::Module(name) => self.send(Command::ScriptRefresh(name)),
            Request::Bar(show) => self.toggle_bar(show),
            Request::ArrangeBar(on) => self.arrange_bar_mode(on),
            Request::Menu(name) => self.menu_from_keys(&name),
            Request::Notifications => self.menu_from_keys("notifications"),
            Request::Quiet => self.send(Command::NotificationsQuiet),
            Request::ClearNotifications => self.send(Command::NotificationsClear),
            Request::Volume(step) => {
                let audio = &self.model.audio;
                let value = (audio.volume + step).clamp(0.0, 1.5);
                self.show_osd(Level::Volume { value, muted: audio.muted && step <= 0.0 });
                self.send(Command::StepVolume(step));
            }
            Request::Mute => {
                let audio = &self.model.audio;
                self.show_osd(Level::Volume { value: audio.volume, muted: !audio.muted });
                self.send(Command::ToggleMute);
            }
            Request::MicMute => self.send(Command::ToggleMicMute),
            Request::Brightness(step) => {
                if self.model.brightness.available {
                    self.show_osd(Level::Brightness((self.model.brightness.value + step).clamp(0.01, 1.0)));
                }
                self.send(Command::StepBrightness(step));
            }
            Request::Osd(what) => {
                let level = if what == "brightness" {
                    Level::Brightness(self.model.brightness.value)
                } else {
                    Level::Volume { value: self.model.audio.volume, muted: self.model.audio.muted }
                };
                self.show_osd(level);
            }
            Request::Media(what) => {
                if let Some(player) = self.model.media.player() {
                    let bus = player.bus.clone();
                    self.send(match what.as_str() {
                        "next" => Command::MediaNext(bus),
                        "previous" => Command::MediaPrevious(bus),
                        _ => Command::MediaPlayPause(bus),
                    });
                }
            }
            Request::Awake => self.act(Action::Send(Command::ToggleAwake), None, 0),
            Request::Reload => self.reload(),
        }
    }

    /// A menu opened by a keybind: under the piece it belongs to when the bar shows it, with
    /// the keyboard (there's no click to grab with, so Esc or the keybind closes it).
    pub(super) fn menu_from_keys(&mut self, name: &str) {
        let (kind, piece_key) = match name {
            "calendar" | "clock" => (Kind::Calendar, "clock"),
            "media" | "music" => (Kind::Media, "media"),
            "sound" | "volume" => (Kind::Sound, "status.volume"),
            "network" | "wifi" => (Kind::Network, "status.network"),
            "bluetooth" => (Kind::Bluetooth, "status.bluetooth"),
            "power" | "battery" => (Kind::Power, "status.battery"),
            "session" => (Kind::Session, "status.session"),
            "machine" | "cpu" => (Kind::Machine, "res.cpu"),
            "traffic" => (Kind::Traffic, "res.network"),
            "keyboard" => (Kind::Keyboard, "status.keyboard"),
            "privacy" => (Kind::Privacy, "status.privacy"),
            "phone" => (Kind::Phone, "status.phone"),
            "notifications" => {
                if !self.model.notifications.own {
                    self.send(Command::NotificationsToggle);
                    return;
                }
                (Kind::Notifications, "status.notifications")
            }
            other => {
                log::warn!("no menu called {other}");
                return;
            }
        };
        let focused = &self.model.compositor.focused_output;
        let Some(bar) = self.bars.iter().find(|b| &b.output_name == focused).or(self.bars.first()) else { return };
        let anchor = bar.surf.pieces.iter().find(|p| p.key == piece_key).map(|p| (p.x, p.w)).unwrap_or((bar.surf.w / 2.0 - 1.0, 2.0));
        let id = bar.surf.id;
        self.open_menu(kind, id, anchor, None);
    }
}

/// Whether the keyboard's ring goes round a piece: the keyboard is on it.
fn ringed(p: &Piece, focus: Option<&str>) -> bool {
    focus == Some(p.key.as_str())
}

/// A panel's pieces, painted with only what changed since last time painted again; the same as
/// the bar, over an optional background.
pub(super) fn render_panel(surf: &mut Surf, pieces: Vec<Piece>, painter: &mut Painter, t: &Theme, background: Option<Rgba>, rise: f32) -> Option<Damage> {
    let hovered = surf.hovered.clone();
    let pressed = surf.pressed.clone();
    let focus = surf.focus.clone();
    let appear = surf.anim.value_from("panel.appear", 0.0, 1.0, t.normal, Ease::OutCubic);
    let shift = (1.0 - appear) * rise;
    let looks: Vec<(f32, f32)> = pieces
        .iter()
        .map(|p| {
            let on = hovered.as_deref() == Some(p.key.as_str());
            let pressing = pressed.as_deref() == Some(p.key.as_str());
            let lift = if p.lift {
                let target = 1.0;
                surf.anim.value(&format!("{}.lift", p.key), target, t.fast, Ease::Expressive)
            } else if super::dips(p) {
                surf.anim.value(&format!("{}.press", p.key), if pressing { super::DIP } else { 1.0 }, t.fast * 0.6, Ease::OutCubic)
            } else {
                1.0
            };
            // The pointer's place lights; the keyboard's is ringed (`ringed`)
            let glow = if p.highlight || p.lift {
                surf.anim.value(&format!("{}.hl", p.key), if pressing { 1.6 } else if on { 1.0 } else { 0.0 }, t.fast, Ease::OutCubic)
            } else {
                0.0
            };
            (lift, glow)
        })
        .collect();
    surf.anim.end();
    surf.wants_frames = surf.anim.moving();
    let scale = surf.scale();
    let (cw, ch) = ((surf.w * scale).ceil().max(1.0) as u32, (surf.h * scale).ceil().max(1.0) as u32);
    let entries: Vec<Entry> = pieces
        .iter()
        .zip(&looks)
        .map(|(p, (lift, glow))| {
            let mut bounds = bounds(p, *lift, shift, scale);
            if p.highlight || ringed(p, focus.as_deref()) {
                let grow = (8.0 * scale).ceil() as i32;
                bounds = (bounds.0 - grow, bounds.1 - grow, bounds.2 + grow * 2, bounds.3 + grow * 2);
            }
            let ring = if ringed(p, focus.as_deref()) { 1 << 40 } else { 0 };
            Entry { key: p.key.clone(), hash: p.content_hash(scale) ^ (glow * 64.0) as u64 ^ ring, bounds, look: (lift.to_bits(), (p.opacity * appear).to_bits()) }
        })
        .collect();

    let full = (0, 0, cw as i32, ch as i32);
    let mut damage: Option<Damage> = None;
    let reuse = match &surf.last {
        Some(last) if last.canvas.width() == cw && last.canvas.height() == ch => {
            // Pieces that came, went or changed
            for new in &entries {
                match last.entries.iter().find(|old| old.key == new.key) {
                    Some(old) if old == new => {}
                    Some(old) => {
                        damage = Some(union(damage, old.bounds));
                        damage = Some(union(damage, new.bounds));
                    }
                    None => damage = Some(union(damage, new.bounds)),
                }
            }
            for old in &last.entries {
                if !entries.iter().any(|new| new.key == old.key) {
                    damage = Some(union(damage, old.bounds));
                }
            }
            true
        }
        _ => false,
    };
    painter.forget(surf.id, &pieces);
    let region = match (reuse, damage) {
        (true, None) => {
            surf.pieces = pieces;
            return None;
        }
        (true, Some(d)) if (d.2 as i64 * d.3 as i64) < (cw as i64 * ch as i64) / 2 => {
            let x0 = d.0.clamp(0, cw as i32);
            let y0 = d.1.clamp(0, ch as i32);
            (x0, y0, (d.0 + d.2).clamp(0, cw as i32) - x0, (d.1 + d.3).clamp(0, ch as i32) - y0)
        }
        _ => full,
    };
    if region.2 <= 0 || region.3 <= 0 {
        surf.pieces = pieces;
        return None;
    }
    let mut patch = Pixmap::new(region.2 as u32, region.3 as u32)?;
    if let Some(color) = background {
        patch.fill(color.skia());
    }
    let origin = (region.0 as f32, region.1 as f32);
    for ((piece, (lift, glow)), entry) in pieces.iter().zip(&looks).zip(&entries) {
        if !overlaps(entry.bounds, region) {
            continue;
        }
        if *glow > 0.01 {
            // A row's layer runs a little past it; a round button's is the button itself
            let round = (piece.w - piece.h).abs() < 1.0;
            let prim = if round {
                Prim::Rect { x: piece.x, y: piece.y + shift, w: piece.w, h: piece.h, radius: piece.h / 2.0, color: t.state_layer(*glow) }
            } else {
                Prim::Rect { x: piece.x - 6.0, y: piece.y + shift, w: piece.w + 12.0, h: piece.h, radius: t.round(12.0), color: t.state_layer(*glow) }
            };
            painter.draw(&mut patch, t, &[prim], -origin.0 / scale, -origin.1 / scale, scale);
        }
        compose(&mut patch, painter, surf.id, piece, t, scale, *lift, appear, shift, origin);
        if ringed(piece, focus.as_deref()) {
            let round = (piece.w - piece.h).abs() < 1.0;
            // Round things get a round ring; short words a little room at their ends
            let side = if !round && piece.h < 28.0 { 6.0 } else { 3.0 };
            let r = if round { piece.h / 2.0 + 3.0 } else { (piece.h / 2.0).min(t.radius) + 3.0 };
            let ring = crate::widgets::outline(piece.x - side, piece.y - 3.0 + shift, piece.w + side * 2.0, piece.h + 6.0, r, 2.0, t.primary);
            painter.draw(&mut patch, t, &[ring], -origin.0 / scale, -origin.1 / scale, scale);
        }
    }
    let mut canvas = match surf.last.take() {
        Some(last) if region != full => last.canvas,
        _ => Pixmap::new(cw, ch)?,
    };
    let (row, stride) = (region.2 as usize * 4, cw as usize * 4);
    let (data, from) = (canvas.data_mut(), patch.data());
    for line in 0..region.3 as usize {
        let at = (region.1 as usize + line) * stride + region.0 as usize * 4;
        data[at..at + row].copy_from_slice(&from[line * row..(line + 1) * row]);
    }
    surf.last = Some(LastFrame { canvas, entries, stars: Vec::new() });
    surf.pieces = pieces;
    Some(region)
}

/// A panel drawn into a picture with no compositor, for `--snapshot --panel`.
#[allow(clippy::too_many_arguments)]
/// `focus` puts the keyboard on a piece, `hover` the pointer.
pub fn preview(what: &str, query: &str, theme: &Theme, painter: &mut Painter, model: &Model, config: &Config, w: f32, h: f32, scale: f32, focus: Option<&str>, hover: Option<&str>) -> Option<Pixmap> {
    let m = POPUP_MARGIN;
    let (mut surf, pieces, background) = match what {
        "launcher" => {
            let mut launcher = crate::launcher::Launcher::new();
            launcher.windows = crate::launcher::open_windows(model);
            launcher.open();
            if !query.is_empty() {
                launcher.type_text(query);
            }
            let requested = HashSet::new();
            let mut view = crate::launcher::View { theme, text: &mut painter.text, model, requested: &requested, requests: Vec::new(), w, h };
            let pieces = launcher.build(&mut view);
            (Surf::offscreen(w, h, scale), pieces, Some(theme.surface.alpha(0.9)))
        }
        "overview" => {
            let mut overview = crate::overview::Overview::new(model);
            overview.query = query.to_string();
            let requested = HashSet::new();
            let output = model.compositor.focused_output.clone();
            let mut view = crate::overview::View { model, theme, text: &mut painter.text, requested: &requested, requests: Vec::new(), output: &output, w, h };
            let pieces = overview.build(&mut view);
            (Surf::offscreen(w, h, scale), pieces, Some(theme.surface.alpha(0.93)))
        }
        "pair" => {
            let ask = match query {
                "pin" => crate::model::PairAsk::Pin,
                "show" => crate::model::PairAsk::ShowPasskey(48_213),
                "allow" => crate::model::PairAsk::Service("0000110b-0000-1000-8000-00805f9b34fb".into()),
                _ => crate::model::PairAsk::Confirm(714_062),
            };
            let pairing = crate::model::Pairing { device: "Pixel Buds".into(), ask };
            let pieces = cards::pair_card(theme, &mut painter.text, &pairing, if query == "pin" { "0000" } else { "" }, w, h);
            (Surf::offscreen(w, h, scale), pieces, Some(SHADE))
        }
        "wifi" => {
            let card = cards::Ask {
                key: "wifi",
                icon: "wifi-high",
                title: "Connect to “Home”",
                message: "This network is secured. Type its password to join it.",
                note: "Kept by NetworkManager once it works",
                busy: false,
                error: if query.is_empty() { "" } else { "That password didn't work." },
                ok: "Connect",
                ok_action: crate::ui::Action::WifiSubmit,
                cancel_action: crate::ui::Action::WifiCancel,
            };
            let pieces = cards::password_card(theme, &mut painter.text, &card, 9, w, h);
            (Surf::offscreen(w, h, scale), pieces, Some(SHADE))
        }
        "settings" => {
            let mut settings = crate::settings::Settings::new();
            // "…@PX": scrolled down that far
            let (query, scroll) = query.split_once('@').map_or((query, 0.0), |(q, px)| (q, px.parse().unwrap_or(0.0)));
            settings.scroll = scroll;
            settings.page = query.parse().unwrap_or(0);
            if let Some(words) = query.strip_prefix("search:") {
                settings.query = words.to_string();
            }
            // "pets:N" shows the Nth pet (from 0), "pets:add" the animals to add
            // "bar:NAME" shows the Bar page with that item picked to move
            if let Some(item) = query.strip_prefix("bar:") {
                settings.page = 1;
                settings.bar = Some(item.to_string());
            }
            if let Some(which) = query.strip_prefix("pets:") {
                settings.page = crate::settings::PETS_PAGE;
                settings.pet = crate::settings::PetPick { selected: which.parse().unwrap_or(0), adding: which == "add" };
            }
            let pieces = settings.build(config, model, theme, &mut painter.text, w, h);
            (Surf::offscreen(w, h, scale), pieces, Some(theme.surface))
        }
        "dashboard" => {
            let dashboard = crate::dashboard::Dashboard::new();
            // The query: a piece to stand on (dash.proc.0 shows that row's End)
            let pieces = dashboard.build(model, theme, &mut painter.text, w, 8.0, Some(query).filter(|q| !q.is_empty()));
            (Surf::offscreen(w, h, scale), pieces, None)
        }
        "clipboard" => {
            let mut history = crate::clipboard::History::default();
            for text in ["ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIK… you@laptop", "https://github.com/cykler01/cykler-caelestia", "Meeting moved to 4 pm, same room.", "cargo build --release && install -Dm755 target/release/asterism ~/.local/bin/"] {
                history.add(crate::clipboard::Content::Text(text.to_string()));
            }
            let mut picker = crate::clipboard::Picker::new();
            picker.query = query.to_string();
            let pieces = picker.build(&history, theme, &mut painter.text, w, h);
            (Surf::offscreen(w, h, scale), pieces, Some(SHADE))
        }
        "shortcuts" => {
            let mut sheet = crate::shortcuts::Sheet::new();
            sheet.query = query.to_string();
            let pieces = sheet.build(theme, &mut painter.text, w, h);
            (Surf::offscreen(w, h, scale), pieces, Some(theme.surface.alpha(0.94)))
        }
        "wallpapers" => {
            let mut picker = crate::wallpapers::Picker::new(&config.wallpaper);
            // `--query moving` or `pictures` shows that kind; `folders` opens the folder list;
            // `find:WORDS` as if typed; `screens` with two screens, the second chosen
            match query {
                "moving" => picker.set_show(crate::wallpapers::Show::Moving),
                "pictures" => picker.set_show(crate::wallpapers::Show::Pictures),
                "folders" => picker.folders = true,
                "screens" => (picker.screens, picker.screen) = (vec!["eDP-1".into(), "HDMI-A-1".into()], Some("HDMI-A-1".into())),
                _ => {
                    if let Some(words) = query.strip_prefix("find:") {
                        picker.type_text(words);
                    }
                }
            }
            let current = crate::config::expand_home(config.wallpaper.image.trim());
            let requested = HashSet::new();
            let mut view = crate::wallpapers::View { theme, text: &mut painter.text, model, requested: &requested, requests: Vec::new(), current: &current, settings: &config.wallpaper, w, h };
            let pieces = picker.build(&mut view);
            (Surf::offscreen(w, h, scale), pieces, Some(theme.surface.alpha(0.92)))
        }
        "toasts" => {
            let list: Vec<&Notification> = model.notifications.list.iter().take(3).collect();
            let (cw, ch, mut pieces) = cards::toasts(theme, &mut painter.text, &list);
            for piece in &mut pieces {
                piece.x += m;
                piece.y += m;
            }
            (Surf::offscreen(cw + m * 2.0, ch + m * 2.0, scale), pieces, None)
        }
        "auth" => {
            let request = crate::model::AuthRequest {
                cookie: "preview".into(),
                message: "Authentication is required to install updated software from the system's repositories.".into(),
                action: "org.freedesktop.packagekit.system-update".into(),
                user: std::env::var("USER").unwrap_or_else(|_| "you".into()),
                error: if query.is_empty() { String::new() } else { "That wasn't it. Try again.".into() },
                busy: false,
                waiting: 0,
            };
            let pieces = cards::auth(theme, &mut painter.text, &request, 7, w, h);
            (Surf::offscreen(w, h, scale), pieces, Some(SHADE))
        }
        "control" => {
            let state = popups::State::default();
            let requested = HashSet::new();
            let mut anim = Animator::new();
            anim.begin();
            let mut ctx = popups::Ctx { model, config, theme, text: &mut painter.text, anim: &mut anim, state: &state, now: chrono::Local::now(), requests: Vec::new(), requested: &requested };
            let built = popups::control(&mut ctx, h - 24.0);
            let mut pieces = built.pieces;
            for piece in &mut pieces {
                piece.x += m;
                piece.y += m;
            }
            (Surf::offscreen(built.w + m * 2.0, built.h + m * 2.0, scale), pieces, None)
        }
        "day" => {
            // What the snapshot read (made up with --demo); `typing` shows the task field with
            // the keyboard, `notes` the notes (`notes@N`: the cursor N bytes in, else at the end)
            let mut state = popups::State::default();
            match query.split_once('@').unwrap_or((query, "")) {
                ("typing", _) => (state.day_field, state.day_typed) = (1, "Book the".into()),
                ("notes", at) => (state.day_field, state.day_cursor) = (2, at.parse().unwrap_or(usize::MAX)),
                _ => {}
            }
            let requested = HashSet::new();
            let mut anim = Animator::new();
            anim.begin();
            let mut ctx = popups::Ctx { model, config, theme, text: &mut painter.text, anim: &mut anim, state: &state, now: chrono::Local::now(), requests: Vec::new(), requested: &requested };
            let built = popups::day(&mut ctx, h - 24.0);
            let mut pieces = built.pieces;
            for piece in &mut pieces {
                piece.x += m;
                piece.y += m;
            }
            (Surf::offscreen(built.w + m * 2.0, built.h + m * 2.0, scale), pieces, None)
        }
        "peek" => {
            // The workspace with the most windows (or the one named by number)
            let ws = model.compositor.workspaces.iter().filter(|w| query.parse::<i64>().map_or(true, |n| w.idx == n)).max_by_key(|w| w.windows.len())?;
            let (cw, ch, mut pieces) = cards::peek(theme, &mut painter.text, ws, &model.app_icons);
            for piece in &mut pieces {
                piece.x += m;
                piece.y += m;
            }
            (Surf::offscreen(cw + m * 2.0, ch + m * 2.0, scale), pieces, None)
        }
        "dock" => {
            // Up, settled, with the piece named in the query under the pointer ("drag" carries
            // the first app half a place along; "sample" pins a few common apps; an edge's
            // name puts it there)
            let mut settings = config.dock.clone();
            settings.pinned = crate::dock::sample_pins(&settings.pinned, query);
            if let Some(edge) = query.split(',').find(|w| matches!(*w, "bottom" | "top" | "left" | "right")) {
                settings.position = edge.to_string();
            }
            let items = crate::dock::items(&settings.pinned, &model.compositor.workspaces, &model.apps);
            let g = crate::dock::Geometry::of(&settings);
            let (sw, sh) = crate::dock::surface_size(&items, &settings, &g);
            let (sw, sh) = (sw as f32, sh as f32);
            let along = g.along(sw, sh);
            let word = query.split(',').find(|w| !matches!(*w, "sample" | "drag" | "bottom" | "top" | "left" | "right" | "")).unwrap_or("");
            let hovered = match word {
                "apps" => Some("dock.launcher".to_string()),
                "trash" => Some("dock.trash".to_string()),
                "" => None,
                app => Some(format!("dock.app.{app}")),
            };
            let carry = query.split(',').any(|w| w == "drag").then(|| {
                let (_, _, placed) = crate::dock::layout(&crate::dock::slots(&items, &settings, None), &g, along);
                let x = placed.iter().find(|(s, _)| matches!(s, crate::dock::Slot::App(_))).map_or(along / 2.0, |(_, x)| x + g.cell * 1.6);
                let y = g.room + g.card_h / 2.0 - 10.0;
                crate::dock::Carry { item: 0, hole: crate::dock::hole(&items, &settings, &g, along, 0, x, y), x, y }
            });
            let mut surf = Surf::offscreen(sw, sh, scale);
            for _ in 0..3 {
                surf.begin_frame();
                let mut view = crate::dock::View {
                    theme,
                    text: &mut painter.text,
                    anim: &mut surf.anim,
                    items: &items,
                    settings: &settings,
                    icons: &model.app_icons,
                    hovered: hovered.as_deref(),
                    pressed: None,
                    shown: true,
                    carry: carry.filter(|_| !items.is_empty()),
                    trash: model.trash,
                    w: along,
                    wanted: Vec::new(),
                    frosted: false,
                };
                let pieces = crate::dock::build(&mut view);
                render_panel(&mut surf, pieces, painter, theme, None, 0.0);
                std::thread::sleep(Duration::from_millis(300));
            }
            return surf.canvas();
        }
        "deskmenu" => {
            let state = popups::State::default();
            let requested = HashSet::new();
            let mut anim = Animator::new();
            anim.begin();
            let mut ctx = popups::Ctx { model, config, theme, text: &mut painter.text, anim: &mut anim, state: &state, now: chrono::Local::now(), requests: Vec::new(), requested: &requested };
            let built = popups::desktop(&mut ctx, (!query.is_empty()).then_some(query));
            let mut pieces = built.pieces;
            for piece in &mut pieces {
                piece.x += m;
                piece.y += m;
            }
            (Surf::offscreen(built.w + m * 2.0, built.h + m * 2.0, scale), pieces, None)
        }
        "pet" => {
            // Every pose in a row, on the wallpaper's colours
            // "cat" or "cat:ginger"; drawn in a grid, a few to a row; "…@snow": snowed on
            let (query, snowed) = query.split_once('@').map_or((query, false), |(q, w)| (q, w == "snow"));
            let (animal, coat) = query.split_once(':').unwrap_or((query, ""));
            let species = crate::pet::Species::from_name(animal).unwrap_or(crate::pet::Species::Cat);
            let coat = crate::pet::draw::coat(species, coat, theme);
            let mut poses = crate::pet::Pet::poses(species);
            if snowed {
                for pet in &mut poses {
                    pet.snowy = 0.85;
                }
            }
            let (cell_w, cell_h, across) = (130.0, 110.0, 4);
            let mut pieces = Vec::new();
            for (i, pet) in poses.iter().enumerate() {
                let mut piece = pet.draw(theme, &coat, 1.0, 0.0);
                piece.key = format!("pet.{i}");
                piece.x = (i % across) as f32 * cell_w - (crate::pet::W - cell_w) / 2.0;
                piece.y = (i / across) as f32 * cell_h - (crate::pet::H - cell_h) + 4.0;
                pieces.push(piece);
            }
            let rows = poses.len().div_ceil(across);
            (Surf::offscreen(cell_w * across as f32, cell_h * rows as f32, scale), pieces, Some(theme.surface))
        }
        "song" => {
            let player = model.media.player()?.clone();
            let art = model.art.get(&player.art_url).cloned();
            let levels = if model.spectrum.is_empty() { crate::spectrum::sample_levels(crate::spectrum::BARS) } else { model.spectrum.clone() };
            let mut pieces = cards::song(theme, &mut painter.text, &player, art, &levels);
            for piece in &mut pieces {
                piece.x += m;
                piece.y += m;
            }
            (Surf::offscreen(cards::SONG_WIDTH + m * 2.0, cards::SONG_HEIGHT + m * 2.0, scale), pieces, None)
        }
        "osd" => {
            let mut pieces = cards::osd(theme, &mut painter.text, &Level::Volume { value: model.audio.volume.max(0.4), muted: false });
            for piece in &mut pieces {
                piece.x += m;
                piece.y += m;
            }
            (Surf::offscreen(cards::OSD_WIDTH + m * 2.0, cards::OSD_HEIGHT + m * 2.0, scale), pieces, None)
        }
        _ => return None,
    };
    surf.focus_for_snapshot(focus.map(String::from));
    if hover.is_some() {
        surf.hover_for_snapshot(hover.map(String::from));
    }
    for _ in 0..2 {
        surf.begin_frame();
        render_panel(&mut surf, pieces.clone(), painter, theme, background, 0.0);
        std::thread::sleep(Duration::from_millis(350));
    }
    surf.canvas()
}
