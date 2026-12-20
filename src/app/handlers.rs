//! The Wayland side: smithay-client-toolkit's handlers for the compositor, outputs, layers,
//! popups, windows, the seat, keyboard and pointer, and the delegate macros.

use super::*;

impl CompositorHandler for App {
    fn scale_factor_changed(&mut self, _: &Connection, _: &QueueHandle<Self>, surface: &wl_surface::WlSurface, factor: i32) {
        if let Some(surf) = self.surf_mut(surface)
            && surf.int_scale != factor
        {
            surf.int_scale = factor;
            surf.dirty = true;
        }
    }

    fn transform_changed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: wl_output::Transform) {}

    fn frame(&mut self, _: &Connection, _: &QueueHandle<Self>, surface: &wl_surface::WlSurface, _: u32) {
        if let Some(surf) = self.surf_mut(surface) {
            surf.frame_pending = false;
            if surf.wants_frames {
                surf.dirty = true;
            }
        }
    }

    fn surface_enter(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: &wl_output::WlOutput) {}

    fn surface_leave(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: &wl_output::WlOutput) {}
}

impl OutputHandler for App {
    fn output_state(&mut self) -> &mut OutputState {
        &mut self.outputs
    }

    fn new_output(&mut self, _: &Connection, _: &QueueHandle<Self>, output: wl_output::WlOutput) {
        self.add_backdrop(output.clone());
        self.add_bar(output.clone());
        self.add_desk(output.clone());
        self.add_edges(output);
    }

    fn update_output(&mut self, _: &Connection, _: &QueueHandle<Self>, output: wl_output::WlOutput) {
        let info = self.outputs.info(&output);
        let name = info.as_ref().and_then(|i| i.name.clone()).unwrap_or_default();
        let height = info.and_then(|i| i.logical_size).map(|(_, h)| h as f32);
        if let Some(bar) = self.bars.iter_mut().find(|b| b.output == output) {
            bar.output_name = name;
            if let Some(height) = height {
                bar.output_height = height;
            }
            bar.surf.dirty = true;
        } else {
            self.add_bar(output.clone());
        }
        self.add_backdrop(output);
    }

    fn output_destroyed(&mut self, _: &Connection, _: &QueueHandle<Self>, output: wl_output::WlOutput) {
        self.backdrops.retain(|b| b.output != output);
        self.edges.retain(|e| e.output != output);
        self.gammas.retain(|g| g.output != output);
        self.desks.retain(|d| d.output != output);
        self.skies.retain(|s| s.output != output);
        // Gone with its screen; it comes back on another at the next tick
        if self.pets.iter().any(|p| p.output == output) {
            self.pets.retain(|p| p.output != output);
            self.props.clear();
        }
        if let Some(index) = self.bars.iter().position(|b| b.output == output) {
            let id = self.bars[index].surf.id;
            if self.popup.as_ref().is_some_and(|p| p.parent == id) {
                self.close_menu();
            }
            self.bars.remove(index);
            self.keep_awake_somewhere();
        }
    }
}

impl LayerShellHandler for App {
    fn closed(&mut self, _: &Connection, _: &QueueHandle<Self>, layer: &LayerSurface) {
        self.pets.retain(|p| &p.layer != layer);
        self.skies.retain(|s| &s.layer != layer);
        if self.peek.as_ref().is_some_and(|p| &p.layer == layer) {
            self.peek = None;
        }
        self.props.retain(|p| &p.layer != layer);
        self.panels.retain(|p| !p.is_layer(layer));
        self.fading.retain(|f| !f.panel.is_layer(layer));
        self.backdrops.retain(|b| &b.layer != layer);
        self.veils.retain(|v| &v.layer != layer);
        self.edges.retain(|e| &e.layer != layer);
        if self.dock.sensor.as_ref().is_some_and(|s| &s.layer == layer) {
            self.dock.sensor = None;
            self.dock.reveal.on_sensor = false;
        }
        if self.catcher.as_ref().is_some_and(|c| &c.layer == layer) {
            self.catcher = None;
        }
        for desk in &mut self.desks {
            desk.parts.retain(|p| &p.layer != layer);
            if desk.dim.as_ref().is_some_and(|d| &d.layer == layer) {
                desk.dim = None;
            }
        }
        self.bars.retain(|b| &b.layer != layer);
        self.keep_awake_somewhere();
    }

    fn configure(&mut self, _: &Connection, _: &QueueHandle<Self>, layer: &LayerSurface, configure: LayerSurfaceConfigure, _: u32) {
        if let Some(edge) = self.edges.iter_mut().find(|e| &e.layer == layer) {
            let (w, h) = configure.new_size;
            if w > 0 && h > 0 {
                edge.surf.w = w as f32;
                edge.surf.h = h as f32;
                edge.surf.configured = true;
                edge.surf.dirty = true;
            }
            return;
        }
        if let Some(index) = self.pets.iter().position(|p| &p.layer == layer) {
            return self.pet_configured(index);
        }
        if let Some(index) = self.skies.iter().position(|s| &s.layer == layer) {
            let (w, h) = configure.new_size;
            return self.sky_configured(index, w, h);
        }
        if let Some(index) = self.veils.iter().position(|v| &v.layer == layer) {
            let (w, h) = configure.new_size;
            return self.veil_configured(index, w, h);
        }
        if self.dock.sensor.as_ref().is_some_and(|s| &s.layer == layer) {
            let (w, h) = configure.new_size;
            return self.dock_sensor_configured(w, h);
        }
        if self.catcher.as_ref().is_some_and(|c| &c.layer == layer) {
            let (w, h) = configure.new_size;
            return self.catcher_configured(w, h);
        }
        if self.peek.as_ref().is_some_and(|p| &p.layer == layer) {
            return self.peek_configured();
        }
        if let Some(index) = self.props.iter().position(|p| &p.layer == layer) {
            return self.prop_configured(index);
        }
        for desk in &mut self.desks {
            let Some(part) = desk.part_mut(layer) else { continue };
            let (w, h) = configure.new_size;
            if w > 0 && h > 0 {
                part.surf.w = w as f32;
                part.surf.h = h as f32;
                part.surf.configured = true;
                part.surf.frame_pending = false;
                part.surf.last = None;
                part.surf.buffers.clear();
                desk.dirty = true;
            }
            return;
        }
        if let Some(backdrop) = self.backdrops.iter_mut().find(|b| &b.layer == layer) {
            let (w, h) = configure.new_size;
            if w > 0 && h > 0 {
                backdrop.surf.w = w as f32;
                backdrop.surf.h = h as f32;
                backdrop.surf.configured = true;
                backdrop.surf.dirty = true;
            }
            return;
        }
        if let Some(panel) = self.panels.iter_mut().find(|p| p.is_layer(layer)) {
            let (w, h) = configure.new_size;
            let surf = &mut panel.surf;
            surf.w = if w > 0 { w as f32 } else { panel.want.0 as f32 };
            surf.h = if h > 0 { h as f32 } else { panel.want.1 as f32 };
            surf.configured = true;
            surf.dirty = true;
            surf.frame_pending = false;
            // The dock's pointer region follows its size
            if panel.kind == PanelKind::Dock {
                self.dock_region();
            }
            return;
        }
        let Some(index) = self.bars.iter().position(|b| &b.layer == layer) else { return };
        let (w, h) = configure.new_size;
        let surf = &mut self.bars[index].surf;
        surf.w = if w > 0 { w as f32 } else { 1920.0 };
        surf.h = if h > 0 { h as f32 } else { self.theme.surface_height() };
        surf.configured = true;
        surf.dirty = true;
        surf.frame_pending = false;
        self.set_input_region(&self.bars[index]);
    }
}

impl PopupHandler for App {
    fn configure(&mut self, _: &Connection, _: &QueueHandle<Self>, popup: &Popup, configure: PopupConfigure) {
        if let Some(open) = self.popup.as_mut()
            && &open.popup == popup
        {
            open.surf.configured = true;
            open.surf.dirty = true;
            open.surf.frame_pending = false;
            open.placed = Some((configure.position.0, configure.position.1, configure.width, configure.height));
            self.catcher_region();
        }
    }

    fn done(&mut self, _: &Connection, _: &QueueHandle<Self>, popup: &Popup) {
        if self.popup.as_ref().is_some_and(|p| &p.popup == popup) {
            self.close_menu();
        }
    }
}

/// The settings app is a window of its own, like any app's.
impl smithay_client_toolkit::shell::xdg::window::WindowHandler for App {
    fn request_close(&mut self, _: &Connection, _: &QueueHandle<Self>, window: &smithay_client_toolkit::shell::xdg::window::Window) {
        if let Some(kind) = self.panels.iter().find(|p| p.is_window(window)).map(|p| p.kind) {
            self.close_panel(kind);
        }
    }

    fn configure(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        window: &smithay_client_toolkit::shell::xdg::window::Window,
        configure: smithay_client_toolkit::shell::xdg::window::WindowConfigure,
        _: u32,
    ) {
        let Some(panel) = self.panels.iter_mut().find(|p| p.is_window(window)) else { return };
        // No size given: ours to choose, the size it had or the one it opened with
        let (w, h) = configure.new_size;
        let surf = &mut panel.surf;
        let w = w.map_or(if surf.configured { surf.w } else { panel.want.0 as f32 }, |w| w.get() as f32);
        let h = h.map_or(if surf.configured { surf.h } else { panel.want.1 as f32 }, |h| h.get() as f32);
        if (w - surf.w).abs() > 0.5 || (h - surf.h).abs() > 0.5 {
            surf.w = w;
            surf.h = h;
            surf.last = None;
        }
        surf.configured = true;
        surf.dirty = true;
        surf.frame_pending = false;
    }
}

impl SeatHandler for App {
    fn seat_state(&mut self) -> &mut SeatState {
        &mut self.seat_state
    }

    fn new_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, seat: wl_seat::WlSeat) {
        self.seat.get_or_insert(seat);
        self.watch_clipboard();
        self.watch_idle();
    }

    fn new_capability(&mut self, _: &Connection, qh: &QueueHandle<Self>, seat: wl_seat::WlSeat, capability: Capability) {
        if capability == Capability::Pointer && self.pointer.is_none() {
            match self.seat_state.get_pointer(qh, &seat) {
                Ok(pointer) => {
                    self.cursor = self.cursor_shapes.as_ref().map(|m| m.get_shape_device(&pointer, qh));
                    // Without it (an older compositor), drags fall back to positions on surfaces
                    self.relative = self.relative_manager.get_relative_pointer(&pointer, qh).ok();
                    self.pointer = Some(pointer);
                }
                Err(error) => log::warn!("no pointer: {error}"),
            }
        }
        if capability == Capability::Keyboard && self.keyboard.is_none() {
            let repeat = Box::new(|app: &mut App, _: &wl_keyboard::WlKeyboard, event: KeyEvent| app.key_event(&event));
            match self.seat_state.get_keyboard_with_repeat(qh, &seat, None, self.handle.clone(), repeat) {
                Ok(keyboard) => self.keyboard = Some(keyboard),
                Err(error) => log::warn!("no keyboard: {error}"),
            }
        }
        self.seat.get_or_insert(seat);
    }

    fn remove_capability(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat, capability: Capability) {
        if capability == Capability::Keyboard
            && let Some(keyboard) = self.keyboard.take()
            && keyboard.version() >= 3
        {
            keyboard.release();
        }
        if capability == Capability::Pointer
            && let Some(pointer) = self.pointer.take()
        {
            self.cursor = None;
            pointer.release();
        }
    }

    fn remove_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat) {}
}

impl KeyboardHandler for App {
    fn enter(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_keyboard::WlKeyboard, surface: &wl_surface::WlSurface, _: u32, _: &[u32], _: &[smithay_client_toolkit::seat::keyboard::Keysym]) {
        self.keyboard_on = Some(surface.clone());
    }

    fn leave(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_keyboard::WlKeyboard, surface: &wl_surface::WlSurface, _: u32) {
        if self.keyboard_on.as_ref() == Some(surface) {
            self.keyboard_on = None;
        }
    }

    fn press_key(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_keyboard::WlKeyboard, _: u32, event: KeyEvent) {
        self.key_event(&event);
    }

    fn repeat_key(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_keyboard::WlKeyboard, _: u32, event: KeyEvent) {
        self.key_event(&event);
    }

    fn release_key(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_keyboard::WlKeyboard, _: u32, _: KeyEvent) {}

    fn update_modifiers(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_keyboard::WlKeyboard, _: u32, modifiers: Modifiers, _: RawModifiers, _: u32) {
        self.shift = modifiers.shift;
        self.modifiers = modifiers;
    }
}

impl PointerHandler for App {
    fn pointer_frame(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_pointer::WlPointer, events: &[PointerEvent]) {
        for event in events {
            if matches!(event.kind, PointerEventKind::Enter { .. } | PointerEventKind::Leave { .. }) {
                log::trace!("pointer {:?} on {:?} at {:?}", event.kind, event.surface.id(), event.position);
            }
            self.pointer_event(event);
        }
    }
}

/// The pointer's motion as such, apart from any surface: what drags follow.
impl smithay_client_toolkit::seat::relative_pointer::RelativePointerHandler for App {
    fn relative_pointer_motion(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &smithay_client_toolkit::reexports::protocols::wp::relative_pointer::zv1::client::zwp_relative_pointer_v1::ZwpRelativePointerV1,
        _: &wl_pointer::WlPointer,
        event: smithay_client_toolkit::seat::relative_pointer::RelativeMotionEvent,
    ) {
        self.relative_motion(event.delta.0 as f32, event.delta.1 as f32);
    }
}

impl ShmHandler for App {
    fn shm_state(&mut self) -> &mut Shm {
        &mut self.shm
    }
}

impl ProvidesRegistryState for App {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.registry
    }
    registry_handlers![OutputState, SeatState];
}

delegate_registry!(App);
smithay_client_toolkit::delegate_dispatch2!(App);
