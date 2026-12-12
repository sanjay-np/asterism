//! Menus opening and closing, and what every `Action` does.

use super::*;

impl App {
    // ---------------------------------------------------------------- menus

    pub(super) fn close_menu(&mut self) {
        self.catcher = None;
        if let Some(popup) = self.popup.take() {
            let parent = popup.parent;
            drop(popup);
            self.requested.remove("scan");
            self.requested.remove("btscan");
            if let Some(bar) = self.bars.iter_mut().find(|b| b.surf.id == parent) {
                bar.surf.dirty = true;
                // Back to never taking the keyboard: focus returns to the window
                bar.layer.set_keyboard_interactivity(KeyboardInteractivity::None);
                bar.layer.commit();
            }
            self.bar_menu_closed(parent);
        }
    }

    /// How tall a menu may be under this bar before it scrolls.
    pub(super) fn menu_room(&self, bar_id: u32) -> f32 {
        let height = self.bars.iter().find(|b| b.surf.id == bar_id).map_or(1080.0, |b| b.output_height);
        (height - self.theme.reserve() - 8.0 - 24.0).max(160.0)
    }

    pub(super) fn positioner(&self, w: f32, h: f32, anchor: (i32, i32, i32, i32)) -> Option<XdgPositioner> {
        let positioner = XdgPositioner::new(&self.xdg).ok()?;
        positioner.set_size(w.ceil() as i32, h.ceil() as i32);
        positioner.set_anchor_rect(anchor.0, anchor.1, anchor.2.max(1), anchor.3.max(1));
        let below = self.theme.on_top;
        positioner.set_anchor(if below { xdg_positioner::Anchor::Bottom } else { xdg_positioner::Anchor::Top });
        positioner.set_gravity(if below { xdg_positioner::Gravity::Bottom } else { xdg_positioner::Gravity::Top });
        let gap = if self.theme.framed() { 0 } else { 8 };
        positioner.set_offset(0, if below { gap } else { -gap });
        positioner.set_constraint_adjustment(
            xdg_positioner::ConstraintAdjustment::SlideX | xdg_positioner::ConstraintAdjustment::SlideY | xdg_positioner::ConstraintAdjustment::FlipY,
        );
        Some(positioner)
    }

    pub(super) fn open_menu(&mut self, kind: Kind, bar_id: u32, piece: (f32, f32), serial: Option<u32>) {
        if self.popup.as_ref().is_some_and(|p| p.kind == kind) {
            self.close_menu();
            return;
        }
        self.close_menu();
        let Some(bar_index) = self.bars.iter().position(|b| b.surf.id == bar_id) else { return };
        let t = &self.theme;
        // Below the bar's band, centred on what was clicked
        let anchor = (piece.0 as i32, t.line() as i32, piece.1.max(1.0) as i32, t.bar_height as i32);
        let mut state = popups::State::default();
        let mut built = self.build_menu(&kind, &mut state);
        let content_h = built.fit(self.menu_room(bar_id));
        let (w, h) = (built.w, built.h);
        let Some(positioner) = self.positioner(w, h, anchor) else { return };
        let wl = self.compositor.create_surface(&self.qh);
        let surf = self.new_surf(wl.clone());
        let Ok(popup) = Popup::from_surface(None, &positioner, &self.qh, wl, &self.xdg) else {
            log::warn!("can't open a menu");
            return;
        };
        let m = POPUP_MARGIN as i32;
        popup.xdg_surface().set_window_geometry(m, m, w.ceil() as i32, h.ceil() as i32);
        // While a menu is open the bar may take the keyboard: the menu gets it through its grab
        // (and some compositors only honour a grab from a surface that can take the keyboard)
        // A click grabs: the menu gets the keyboard and closes when you click elsewhere. A keybind
        // has no click to grab with, so the bar takes the keyboard instead (Esc closes)
        let interactivity = if serial.is_some() { KeyboardInteractivity::OnDemand } else { KeyboardInteractivity::Exclusive };
        self.bars[bar_index].layer.set_keyboard_interactivity(interactivity);
        self.bars[bar_index].layer.commit();
        self.bars[bar_index].layer.get_popup(popup.xdg_popup());
        if let (Some(seat), Some(serial)) = (&self.seat, serial) {
            popup.xdg_popup().grab(seat, serial);
        }
        popup.wl_surface().commit();
        let mut surf = surf;
        surf.w = w + POPUP_MARGIN * 2.0;
        surf.h = h + POPUP_MARGIN * 2.0;
        surf.scale120 = self.bars[bar_index].surf.scale120;
        surf.int_scale = self.bars[bar_index].surf.int_scale;
        surf.pieces = built.pieces;
        if let Kind::Tray(_) = kind {
            state.tray_path.clear();
        }
        self.popup = Some(PopupSurface {
            blur: Default::default(),
            surf,
            popup,
            kind,
            parent: bar_id,
            anchor,
            state,
            scroll: 0.0,
            content_h,
            view_h: h,
            focusables: Vec::new(),
            placed: None,
        });
        if serial.is_none() {
            self.open_catcher(bar_index);
        }
        self.bars[bar_index].surf.dirty = true;
    }

    pub(super) fn build_menu(&mut self, kind: &Kind, state: &mut popups::State) -> popups::Built {
        let mut anim = Animator::new();
        anim.begin();
        self.build_menu_with(kind, state, &mut anim)
    }

    pub(super) fn build_menu_with(&mut self, kind: &Kind, state: &mut popups::State, anim: &mut Animator) -> popups::Built {
        let mut ctx = popups::Ctx {
            model: &self.model,
            config: &self.config,
            theme: &self.theme,
            text: &mut self.painter.text,
            anim,
            state,
            now: chrono::Local::now(),
            requests: Vec::new(),
            requested: &self.requested,
        };
        let built = popups::build(kind, &mut ctx);
        let requests = std::mem::take(&mut ctx.requests);
        for request in requests {
            match &request {
                Command::FetchArt(url) => {
                    self.requested.insert(url.clone());
                }
                Command::ScanWifi => {
                    self.requested.insert("scan".into());
                }
                Command::ScanBluetooth => {
                    self.requested.insert("btscan".into());
                }
                Command::LoadApps => {
                    self.requested.insert("apps".into());
                }
                _ => {}
            }
            self.send(request);
        }
        built
    }

    // ---------------------------------------------------------------- actions

    pub(super) fn act(&mut self, action: Action, origin: Option<(u32, (f32, f32))>, serial: u32) {
        match action {
            Action::DockClick(_) | Action::DockLaunch(_) | Action::DockMenu(_) | Action::DockPin(..) | Action::DockClose(_) | Action::DockTrash | Action::DockTrashArm | Action::DockTrashEmpty => self.dock_act(action),
            Action::Send(Command::ToggleAwake) if self.idle_inhibit.is_some() => self.toggle_awake(),
            Action::Send(command) => self.send(command),
            Action::Menu(kind) => {
                if let Some((bar, piece)) = origin {
                    self.open_menu(kind, bar, piece, Some(serial));
                }
            }
            Action::CloseMenu => {
                self.close_menu();
                self.close_panel(PanelKind::Control);
                self.close_panel(PanelKind::DeskMenu);
                if self.panel_index(PanelKind::Day).is_some() {
                    self.close_day();
                }
            }
            Action::Month(month) => {
                if let Some(popup) = self.popup.as_mut() {
                    popup.state.month = month;
                    popup.surf.dirty = true;
                } else if self.panel_index(PanelKind::Day).is_some() {
                    self.day_state.month = month;
                    self.redraw_day();
                }
            }
            Action::Submenu(path) => {
                if let Some(popup) = self.popup.as_mut() {
                    popup.state.tray_path = path;
                    popup.surf.dirty = true;
                }
            }
            Action::Arm(key) => {
                if let Some(popup) = self.popup.as_mut() {
                    popup.state.armed = Some(key);
                    popup.surf.dirty = true;
                } else if let Some(index) = self.panel_index(PanelKind::Control) {
                    self.control_state.armed = Some(key);
                    self.panels[index].surf.dirty = true;
                }
            }
            Action::ToggleControl => self.toggle_control(None),
            Action::ToggleDay => self.toggle_day(None),
            Action::DayFocus(field) => self.day_focus(field),
            Action::DayToggle(index) => self.day_toggle(index),
            Action::DayRemove(index) => self.day_remove(index),
            Action::DayClearDone => self.day_clear_done(),
            Action::AuthSubmit => self.auth_submit(),
            Action::AuthCancel => self.auth_cancel(),
            Action::Launch(index) => self.launch(index),
            Action::Move(by) => {
                self.launcher.step(by);
                if let Some(index) = self.panel_index(PanelKind::Launcher) {
                    self.panels[index].surf.dirty = true;
                }
            }
            Action::ToggleLauncher => self.toggle_launcher(None),
            Action::ToggleWallpapers => self.toggle_wallpapers(None),
            Action::Timer(timer) => self.timer_action(timer),
            Action::ToggleNightLight => self.toggle_night_light(None),
            Action::ToggleClipboard => self.toggle_clipboard(None),
            Action::ToggleDashboard => self.toggle_dashboard(None),
            // A button for an app opens it; it doesn't close it again
            Action::ToggleSettings => self.toggle_settings(Some(true)),
            Action::CloseSettings => self.toggle_settings(Some(false)),
            Action::LockNow => self.start_lock(),
            Action::WifiAsk(ssid) => self.wifi_ask(ssid),
            Action::WifiSubmit => self.wifi_submit(),
            Action::WifiCancel => self.wifi_cancel(),
            Action::PairAnswer(answer) => self.pair_answer(answer),
            Action::ToggleOverview => self.toggle_overview(None),
            Action::OverviewWindow(_) | Action::OverviewWorkspace(_) | Action::OverviewClose(_) => self.overview_action(&action),
            Action::SetSetting(keys, value) => self.set_setting(&keys, &value),
            Action::SettingsBarPick(item) => self.settings_bar_pick(item),
            Action::BarArrange(how) => self.arrange_bar(&how),
            Action::ArrangeBar(on) => self.arrange_bar_mode(on),
            Action::MoveWindow => self.move_window(serial),
            Action::EditWidgets(on) => self.edit_widgets(on),
            Action::WidgetAdd(kind) => self.show_widget(&kind, true),
            Action::WidgetRemove(kind) => self.show_widget(&kind, false),
            Action::PetNext(slot) => self.pet_action(slot, true),
            Action::PetAway(slot) => self.pet_action(slot, false),
            Action::PetAdd(entry) => {
                // The new one is the last; in Settings it's the one shown next
                let at = self.config.pet.entries().len();
                self.pet_add(&entry);
                self.settings_pet(crate::settings::PetPick { selected: at, adding: false });
            }
            Action::SettingsPet(which) => {
                let pick = match which {
                    Some(selected) => crate::settings::PetPick { selected, adding: false },
                    None => crate::settings::PetPick { selected: 0, adding: true },
                };
                self.settings_pet(pick);
            }
            Action::PetSettings(slot) => {
                self.toggle_settings(Some(true));
                if let Some(settings) = self.settings.as_mut() {
                    settings.page = crate::settings::PETS_PAGE;
                    settings.scroll = 0.0;
                    settings.query.clear();
                }
                self.settings_pet(crate::settings::PetPick { selected: slot, adding: false });
            }
            Action::PetFeed => self.pet_feed(),
            Action::PetPlay => self.pet_play(),
            Action::PetYarn => self.pet_yarn(),
            Action::PetBed(put) => self.pet_bed(put),
            Action::NextPhoto => {
                self.photo_step += 1;
                for desk in &mut self.desks {
                    desk.dirty = true;
                }
            }
            Action::EditNote => {
                // The note's row in Settings, ready to type into
                self.toggle_settings(Some(true));
                if let Some(settings) = self.settings.as_mut() {
                    settings.page = 3;
                    settings.scroll = 0.0;
                    settings.editing = Some((vec!["widgets".into(), "note".into()], self.config.widgets.note.clone()));
                }
                if let Some(index) = self.panel_index(PanelKind::Settings) {
                    self.panels[index].surf.dirty = true;
                }
            }
            Action::SettingsPage(page) => {
                if let Some(settings) = self.settings.as_mut() {
                    settings.page = page;
                    settings.editing = None;
                    settings.scroll = 0.0;
                    settings.query.clear();
                }
                if let Some(index) = self.panel_index(PanelKind::Settings) {
                    self.panels[index].surf.dirty = true;
                }
            }
            Action::SettingsEdit(keys) => {
                let current = crate::settings::text_value(&self.config, &keys);
                if let Some(settings) = self.settings.as_mut() {
                    settings.editing = Some((keys, current));
                }
                if let Some(index) = self.panel_index(PanelKind::Settings) {
                    self.panels[index].surf.dirty = true;
                }
            }
            Action::DashSort(memory) => {
                if let Some(dashboard) = self.dashboard.as_mut() {
                    dashboard.sort = if memory { crate::dashboard::Sort::Memory } else { crate::dashboard::Sort::Cpu };
                    dashboard.armed = None;
                }
                if let Some(index) = self.panel_index(PanelKind::Dashboard) {
                    self.panels[index].surf.dirty = true;
                }
            }
            Action::DashEnd(pid) => {
                if let Some(dashboard) = self.dashboard.as_mut() {
                    // The first click arms it, the second sends the end
                    if dashboard.armed == Some(pid) {
                        dashboard.armed = None;
                        self.send(Command::EndProcess(pid));
                    } else {
                        dashboard.armed = Some(pid);
                    }
                }
                if let Some(index) = self.panel_index(PanelKind::Dashboard) {
                    self.panels[index].surf.dirty = true;
                }
            }
            Action::ClipCopy(_) | Action::ClipForget(_) | Action::ClipClear | Action::ClipMove(_) => self.clipboard_action(&action),
            Action::Wallpaper(index) => self.choose_wallpaper(index),
            Action::RandomWallpaper => self.step_wallpaper(0),
            Action::WallpaperFolders(open) => {
                if let Some(picker) = self.picker.as_mut() {
                    picker.folders = open;
                }
                if let Some(index) = self.panel_index(PanelKind::Wallpapers) {
                    self.panels[index].surf.dirty = true;
                }
            }
            Action::WallpaperFolder(dir) => self.set_wallpaper_folder(&dir),
            Action::ChooseWallpaperFolder => self.choose_wallpaper_folder(),
            Action::WallpaperScreen(screen) => {
                if let Some(picker) = self.picker.as_mut() {
                    picker.screen = screen;
                }
                if let Some(index) = self.panel_index(PanelKind::Wallpapers) {
                    self.panels[index].surf.dirty = true;
                }
            }
            Action::WallpaperShow(show) => {
                if let Some(picker) = self.picker.as_mut() {
                    picker.set_show(show);
                }
                if let Some(index) = self.panel_index(PanelKind::Wallpapers) {
                    self.panels[index].surf.dirty = true;
                }
            }
            Action::OpenSettings(page) => {
                // The picker covers the screen: it gives way to the window
                self.close_panel(PanelKind::Wallpapers);
                self.toggle_settings(Some(true));
                if let Some(settings) = self.settings.as_mut() {
                    settings.page = page;
                    settings.editing = None;
                    settings.scroll = 0.0;
                    settings.query.clear();
                }
                if let Some(index) = self.panel_index(PanelKind::Settings) {
                    self.panels[index].surf.dirty = true;
                }
            }
            Action::WallpaperMove(by) => {
                if let Some(picker) = self.picker.as_mut() {
                    picker.step(by);
                }
                if let Some(index) = self.panel_index(PanelKind::Wallpapers) {
                    self.panels[index].surf.dirty = true;
                }
            }
            Action::HideToast(id) => self.hide_toast(id),
            Action::Both(first, second) => {
                self.act(*first, origin, serial);
                self.act(*second, origin, serial);
            }
        }
    }
}
