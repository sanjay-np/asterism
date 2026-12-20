//! The pointer: which surface it's on, hover, presses, the wheel, and where each goes.

use super::*;

impl App {
    pub(super) fn pointer_event(&mut self, event: &PointerEvent) {
        // Coming onto a bar brings it out (with `autohide`); onto anything else, it's on no bar
        match event.kind {
            PointerEventKind::Enter { .. } => self.bar_pointer(self.bars.iter().position(|b| b.surf.is(&event.surface)), true),
            PointerEventKind::Leave { .. } => {
                if let Some(index) = self.bars.iter().position(|b| b.surf.is(&event.surface)) {
                    self.bar_pointer(Some(index), false);
                }
                if self.bars.iter().any(|b| b.surf.is(&event.surface)) || self.backdrops.iter().any(|b| b.surf.is(&event.surface)) || self.desks.iter().any(|d| d.has(&event.surface)) {
                    self.sky_pointer_left();
                }
            }
            _ => {}
        }
        if self.catcher_pointer(event) {
            return;
        }
        if let Some(index) = self.pets.iter().position(|p| p.surf.is(&event.surface)) {
            return self.pet_pointer_event(index, event);
        }
        if let Some(index) = self.props.iter().position(|p| p.surf.is(&event.surface)) {
            return self.prop_pointer_event(index, event);
        }
        if self.dock_pointer(event) {
            return;
        }
        // Where the pointer is, for the pet: on the desktop, its widgets or the bar
        if matches!(event.kind, PointerEventKind::Motion { .. } | PointerEventKind::Enter { .. }) {
            let (x, y) = (event.position.0 as f32, event.position.1 as f32);
            let seen = if let Some(desk) = self.desks.iter().find(|d| d.has(&event.surface)) {
                desk.to_output(&event.surface, x, y).map(|(_, y)| (desk.output.clone(), y))
            } else if let Some(backdrop) = self.backdrops.iter().find(|b| b.surf.is(&event.surface)) {
                Some((backdrop.output.clone(), y))
            } else {
                self.bars.iter().find(|b| b.surf.is(&event.surface)).map(|b| (b.output.clone(), if self.theme.on_top { y } else { b.output_height - b.surf.h + y }))
            };
            if let Some((output, y)) = seen {
                self.saw_pointer(&output, x, y);
                self.sky_pointer(&output, x, y);
                self.sky_over = true;
            }
        }
        if let Some(index) = self.desks.iter().position(|d| d.has(&event.surface)) {
            return self.desk_pointer(index, event);
        }
        if let Some(index) = self.backdrops.iter().position(|b| b.surf.is(&event.surface)) {
            return self.backdrop_pointer(index, event);
        }
        let (x, y) = (event.position.0 as f32, event.position.1 as f32);
        let Some(which) = self.which(&event.surface) else { return };
        let in_popup = which == Which::Popup;
        match event.kind {
            PointerEventKind::Enter { serial } => {
                self.enter_serial = serial;
                self.cursor_shape = None;
                self.hover(which, Some((x, y)));
            }
            PointerEventKind::Leave { .. } if self.bar_carrying(which) => {}
            PointerEventKind::Leave { .. } => self.hover(which, None),
            PointerEventKind::Motion { .. } if self.bar_carrying(which) => self.bar_carry_motion(x, y),
            PointerEventKind::Release { .. } if self.bar_carrying(which) => self.bar_carry_release(x, y),
            PointerEventKind::Motion { .. } => {
                if self.overview.as_ref().is_some_and(|o| o.carry.is_some()) {
                    self.overview_motion(x, y);
                }
                self.hover(which, Some((x, y)));
                if self.drag.is_some() {
                    self.slide(x, false);
                }
            }
            PointerEventKind::Press { button, serial, .. } => self.press(which, x, y, button, serial),
            PointerEventKind::Release { .. } => {
                if self.drag.is_some() {
                    self.slide(x, true);
                }
                if self.overview.as_ref().is_some_and(|o| o.carry.is_some()) {
                    self.overview_drop(x, y);
                }
                if let Some(surf) = self.surf_of(which) {
                    surf.pressed = None;
                    surf.dirty = true;
                }
            }
            PointerEventKind::Axis { vertical, .. } => {
                // The settings window scrolls its page
                if let Which::Panel(i) = which
                    && self.panels.get(i).is_some_and(|p| p.kind == PanelKind::Settings)
                {
                    let pixels = if vertical.value120 != 0 {
                        vertical.value120 as f32 / 120.0 * 48.0
                    } else if vertical.discrete != 0 {
                        vertical.discrete as f32 * 48.0
                    } else {
                        vertical.absolute as f32
                    };
                    self.scroll_settings(pixels);
                    return;
                }
                // A long menu scrolls, unless what's under the pointer takes the wheel itself
                if in_popup
                    && let Some(popup) = self.popup.as_mut()
                    && popup.max_scroll() > 0.0
                    && !popup.surf.hit(x, y).is_some_and(|p| p.actions.up.is_some() || p.actions.down.is_some())
                {
                    let pixels = if vertical.value120 != 0 {
                        vertical.value120 as f32 / 120.0 * 48.0
                    } else if vertical.discrete != 0 {
                        vertical.discrete as f32 * 48.0
                    } else {
                        vertical.absolute as f32
                    };
                    popup.scroll_to(popup.scroll + pixels);
                    return;
                }
                let steps = self.wheel_steps(&vertical);
                if steps == 0 {
                    return;
                }
                let Some(piece) = self.surf_of(which).and_then(|s| s.hit(x, y)) else { return };
                let action = if steps < 0 { piece.actions.up.clone() } else { piece.actions.down.clone() };
                if let Some(action) = action {
                    for _ in 0..steps.unsigned_abs().min(3) {
                        self.act(action.clone(), None, 0);
                    }
                }
            }
        }
    }

    /// Wheels click in steps of 120; touchpads glide, so their pixels add up to steps.
    pub(super) fn wheel_steps(&mut self, vertical: &smithay_client_toolkit::seat::pointer::AxisScroll) -> i32 {
        if vertical.value120 != 0 {
            self.scroll += vertical.value120 as f64 / 120.0;
        } else if vertical.discrete != 0 {
            return vertical.discrete;
        } else {
            self.scroll += vertical.absolute / 24.0;
        }
        let whole = self.scroll.trunc();
        self.scroll -= whole;
        whole as i32
    }

    pub(super) fn hover(&mut self, which: Which, at: Option<(f32, f32)>) {
        if let Which::Panel(i) = which
            && self.panels.get(i).is_some_and(|p| p.kind == PanelKind::Toasts)
        {
            self.toasts_hovered = at.is_some();
        }
        let Some(surf) = self.surf_of(which) else { return };
        surf.pointer = at;
        let hit = at.and_then(|(x, y)| surf.hit(x, y));
        let key = hit.map(|p| p.key.clone());
        // Close to a star of a page: whose window that is
        let target = match (hit, at) {
            (Some(piece), Some((x, y))) if !piece.targets.is_empty() => piece
                .targets
                .iter()
                .map(|t| ((x - piece.x - t.x).hypot(y - piece.y - t.y), t))
                .filter(|(d, _)| *d < 18.0)
                .min_by(|a, b| a.0.total_cmp(&b.0))
                .map(|(_, t)| (piece.x + t.x, t.label.clone(), t.app.clone())),
            _ => None,
        };
        let clickable = hit.is_some_and(|p| !p.actions.is_empty() && !matches!(p.actions.left, Some(Action::MoveWindow)));
        let grab = hit.is_some_and(|p| p.key.starts_with("arrange.grab."));
        let centre = hit.map_or(0.0, |p| p.x + p.w / 2.0);
        let page = key.clone();
        // A window's star: its app's icon goes beside its name, looked up once
        let wanted_icon = target.as_ref().map(|(_, _, app)| app.clone()).filter(|app| !app.is_empty());
        if key != surf.hovered || target != surf.target {
            if key.is_some() {
                surf.focus = None;
            }
            surf.hovered = key;
            surf.target = target;
            surf.dirty = true;
        }
        if at.is_some() {
            self.set_cursor(if grab { Shape::Grab } else if clickable { Shape::Pointer } else { Shape::Default });
        }
        if let Some(app) = wanted_icon
            && !self.model.app_icons.contains_key(&app)
            && self.requested.insert(format!("icon:{app}"))
        {
            self.send(Command::AppIcon(app));
        }
        // On a bar, a page dot shows its workspace a moment later
        if let Which::Bar(bar) = which {
            self.peek_hover(bar, page.as_deref(), centre);
        }
    }

    pub(super) fn press(&mut self, which: Which, x: f32, y: f32, button: u32, serial: u32) {
        // On the bar, a middle press (or any left press in arrange mode) picks an item up
        if let Which::Bar(bar) = which
            && self.bar_pick_up(bar, x, y, button)
        {
            return;
        }
        let bar_id = match which {
            Which::Bar(i) => self.bars.get(i).map(|b| b.surf.id),
            _ => None,
        };
        let panel = match which {
            Which::Panel(i) => self.panels.get(i).map(|p| p.kind),
            _ => None,
        };
        let Some(surf) = self.surf_of(which) else { return };
        let Some(piece) = surf.hit(x, y).cloned() else {
            // Around the launcher or the control centre: a click there puts it away
            if let Some(kind @ (PanelKind::Launcher | PanelKind::Control | PanelKind::Wallpapers | PanelKind::Shortcuts | PanelKind::Clipboard | PanelKind::Dashboard | PanelKind::Overview | PanelKind::DeskMenu)) = panel {
                self.close_panel(kind);
            }
            if panel == Some(PanelKind::Day) {
                self.close_day();
            }
            return;
        };
        surf.pressed = Some(piece.key.clone());
        surf.dirty = true;
        let drag_on = match (which, panel) {
            (Which::Popup, _) => Some(DragOn::Popup),
            (_, Some(PanelKind::Control)) => Some(DragOn::Control),
            _ => None,
        };
        if let Some(on) = drag_on
            && button == BTN_LEFT
            && let Some((slider, max)) = piece.actions.drag
        {
            let drag = Drag { key: piece.key.clone(), slider, max, left: piece.x + 7.0, width: (piece.w - 14.0).max(1.0), sent: Instant::now() - Duration::from_secs(1), value: 0.0 };
            self.drag = Some((on, drag));
            self.slide(x, false);
            return;
        }
        // In the overview, a window is picked up, not clicked
        if panel == Some(PanelKind::Overview) && button == BTN_LEFT && self.overview_pick(&piece, x, y) {
            return;
        }
        let action = match button {
            BTN_LEFT => piece.actions.left.clone(),
            BTN_RIGHT => piece.actions.right.clone(),
            BTN_MIDDLE => piece.actions.middle.clone(),
            _ => None,
        };
        if let Some(action) = action {
            // A menu opened from the bar hangs under the piece that opened it
            let origin = bar_id.map(|id| (id, (piece.x, piece.w)));
            self.act(action, origin, serial);
        }
    }
}
