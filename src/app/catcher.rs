//! A menu opened by a keybind has no click to grab the pointer with, so the compositor wouldn't
//! tell it about a click elsewhere, and it stayed open until Esc. While such a menu is open, an
//! invisible layer covers its screen, with holes for the bar and the menu: a press on it is a
//! click elsewhere, and closes the menu. (A menu opened by a click has its grab and needs none.)

use super::*;

pub(super) struct Catcher {
    pub surf: Surf,
    pub layer: LayerSurface,
}

impl App {
    /// Puts the catcher over the screen of this bar's menu.
    pub(super) fn open_catcher(&mut self, bar_index: usize) {
        let output = self.bars[bar_index].output.clone();
        let wl = self.compositor.create_surface(&self.qh);
        let surf = self.new_surf(wl.clone());
        let layer = self.layer_shell.create_layer_surface(&self.qh, wl, Layer::Top, Some("asterism-catcher"), Some(&output));
        layer.set_anchor(Anchor::TOP | Anchor::BOTTOM | Anchor::LEFT | Anchor::RIGHT);
        layer.set_size(0, 0);
        // The whole screen, bar included (the bar's own band is left out of its input)
        layer.set_exclusive_zone(-1);
        layer.set_keyboard_interactivity(KeyboardInteractivity::None);
        layer.commit();
        log::debug!("catcher: up for a menu opened by a key");
        self.catcher = Some(Catcher { surf, layer });
    }

    /// Its size from the compositor: an invisible pixel stretched over it.
    pub(super) fn catcher_configured(&mut self, w: u32, h: u32) {
        let Some(catcher) = self.catcher.as_mut() else { return };
        log::debug!("catcher: {w}×{h}");
        catcher.surf.w = w.max(1) as f32;
        catcher.surf.h = h.max(1) as f32;
        catcher.surf.configured = true;
        desk::present_fill(&mut catcher.surf, crate::theme::Rgba { r: 0.0, g: 0.0, b: 0.0, a: 0.0 }, &mut self.pool);
        self.catcher_region();
    }

    /// Everything but the bar's band and the menu takes the pointer. Called again when the
    /// compositor says where the menu went.
    pub(super) fn catcher_region(&mut self) {
        let Some(catcher) = self.catcher.as_ref().filter(|c| c.surf.configured) else { return };
        let Some(popup) = self.popup.as_ref() else { return };
        let Some(bar) = self.bars.iter().find(|b| b.surf.id == popup.parent) else { return };
        let Some(wl) = catcher.surf.wl.as_ref() else { return };
        let (w, h) = (catcher.surf.w as i32, catcher.surf.h as i32);
        let t = &self.theme;
        // The bar's surface sits on its edge; the menu's place is given from its corner
        let bar_y = if t.on_top { 0 } else { h - bar.surf.h as i32 };
        let band = t.reserve().ceil() as i32;
        let Ok(region) = Region::new(&self.compositor) else { return };
        region.add(0, 0, w, h);
        region.subtract(0, if t.on_top { 0 } else { h - band }, w, band);
        if let Some((x, y, mw, mh)) = popup.placed {
            region.subtract(x, bar_y + y, mw, mh);
        }
        wl.set_input_region(Some(region.wl_region()));
        wl.commit();
    }

    /// A press on the catcher: a click beside the menu.
    pub(super) fn catcher_pointer(&mut self, event: &PointerEvent) -> bool {
        if !self.catcher.as_ref().is_some_and(|c| c.surf.is(&event.surface)) {
            return false;
        }
        match event.kind {
            PointerEventKind::Enter { .. } => self.set_cursor(Shape::Default),
            PointerEventKind::Press { button, .. } => {
                log::debug!("catcher: a click beside the menu ({button} at {:?})", event.position);
                self.close_menu();
            }
            _ => {}
        }
        true
    }
}
