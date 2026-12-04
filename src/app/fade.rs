//! Panels going away: instead of vanishing, a closed panel's last frame fades out, as quickly as
//! panels come in. The panel's own state is gone by then (the launcher's grid, the picker…), so
//! nothing is built again: its surface keeps showing the last picture, at less and less opacity,
//! taking no pointer and no keys, and is dropped once it's clear.

use super::*;
use super::shell::{Panel, Role};

pub(super) struct Fading {
    pub panel: Panel,
    /// The last frame as it was drawn, faded from.
    from: Pixmap,
    start: Instant,
}

/// Whether a kind of panel fades when it closes: not the dock (it slides away by itself) and
/// not the settings window (the compositor closes windows its own way).
fn fades(kind: PanelKind) -> bool {
    !matches!(kind, PanelKind::Dock | PanelKind::Settings)
}

impl App {
    /// Takes a closing panel aside to fade, when it has a frame to fade from; otherwise it's
    /// simply dropped (with the rest of `close_panel`).
    pub(super) fn fade_out(&mut self, kind: PanelKind) {
        if !fades(kind) || self.theme.fast < 1.0 {
            return;
        }
        let mut index = 0;
        while index < self.panels.len() {
            let panel = &self.panels[index];
            let ready = panel.kind == kind && panel.surf.configured && matches!(panel.role, Role::Layer(_)) && panel.surf.last.is_some();
            if !ready {
                index += 1;
                continue;
            }
            let mut panel = self.panels.remove(index);
            let Some(from) = panel.surf.last.as_ref().map(|l| l.canvas.clone()) else { continue };
            // Out of the way at once: clicks and keys go to whatever is under it, no blur
            panel.blur = Default::default();
            if let Role::Layer(layer) = &panel.role {
                layer.set_keyboard_interactivity(KeyboardInteractivity::None);
            }
            if let (Some(wl), Ok(region)) = (&panel.surf.wl, Region::new(&self.compositor)) {
                wl.set_input_region(Some(region.wl_region()));
                wl.commit();
            }
            self.painter.forget_surface(panel.surf.id);
            self.fading.push(Fading { panel, from, start: Instant::now() });
            // Should its frames never come (a screen turned off), it still goes
            let wait = Duration::from_millis((self.theme.fast * 3.0) as u64 + 100);
            let _ = self.handle.insert_source(Timer::from_duration(wait), move |_, _, app| {
                app.fading.retain(|f| f.start.elapsed() < wait);
                TimeoutAction::Drop
            });
        }
    }

    /// A frame of each fading panel whose last one has been shown; the done ones go.
    pub(super) fn step_fades(&mut self) {
        let length = self.theme.fast.max(1.0) / 1000.0;
        self.fading.retain(|f| f.start.elapsed().as_secs_f32() < length);
        for fading in &mut self.fading {
            let surf = &mut fading.panel.surf;
            if surf.frame_pending {
                continue;
            }
            let t = (fading.start.elapsed().as_secs_f32() / length).clamp(0.0, 1.0);
            // Quick at first, settling at clear
            let opacity = (1.0 - t) * (1.0 - t);
            let Some(mut canvas) = Pixmap::new(fading.from.width(), fading.from.height()) else { continue };
            crate::render::blend_over(&mut canvas, &fading.from, 0, 0, opacity);
            let full = (0, 0, canvas.width() as i32, canvas.height() as i32);
            surf.last = Some(LastFrame { canvas, entries: Vec::new(), stars: Vec::new() });
            present(surf, full, &mut self.pool, &self.qh);
        }
    }
}
