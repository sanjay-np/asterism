//! The sky as the app runs it (`crate::sky` says what falls and how): one layer surface over
//! each screen, on Top (over the windows, under a fullscreen one) or, with `over_windows` off,
//! on Bottom (on the wallpaper, under the windows). It takes no input, so every click goes
//! through, and no keyboard.
//!
//! It draws straight into buffers of its own (two, from a pool of its own, gone with it),
//! clearing and sending only the tiles anything was drawn on (`paint::Tiles`), and asks for a
//! frame only when the compositor has shown the last one: hidden (a fullscreen window over it,
//! the screen off), it hardly runs. Each frame it's told where things can settle: the tops of
//! the windows the compositor says where they are (Hyprland: all of them; niri: the floating
//! ones, since niri doesn't say where tiled ones are scrolled to), and the dock's card.

use super::*;
use crate::sky::{Held, Kept, Ledge, Sky, Walker, World};
use smithay_client_toolkit::shm::slot::Buffer;

pub(super) struct SkySurface {
    pub surf: Surf,
    pub layer: LayerSurface,
    pub output: wl_output::WlOutput,
    /// On the Top layer (over the windows), else Bottom.
    pub over: bool,
    pub sky: Sky,
    pub stepped: Instant,
    /// Its own buffers, each with what's drawn in it (to put back before drawing again).
    pool: Option<SlotPool>,
    frames: Vec<(Buffer, Held)>,
    /// The buffers' size, in pixels.
    size: (i32, i32),
    /// What lies still, drawn once and kept (`crate::sky::Kept`).
    kept: Kept,
    /// What the compositor shows now: with this frame's, what has changed.
    shown: Held,
    /// The workspace shown last frame: another one brings other windows, whose tops start bare.
    workspace: Option<i64>,
}

/// The dock's ledge key: no window has it.
const DOCK: u64 = u64::MAX - 1;
/// The pointer's, resting still over the wallpaper: snow settles on it.
const POINTER: u64 = u64::MAX - 2;

/// A left press on the wallpaper, followed: let go after a drag it throws, else it puffs.
pub(super) struct Press {
    output: wl_output::WlOutput,
    from: (f32, f32),
    /// Where the pointer has been lately, and when (the last tenth of a second or so).
    trail: Vec<((f32, f32), Instant)>,
}

/// The intensities `msg sky more|less` steps through, in percent.
const INTENSITIES: [i64; 8] = [10, 25, 50, 75, 100, 150, 200, 300];

impl App {
    /// What falls now, or None when nothing is wanted on screen at all.
    fn sky_wanted(&self) -> bool {
        let kind = self.config.sky.kind.trim().to_lowercase();
        if kind == "off" || kind.is_empty() {
            return false;
        }
        let now = chrono::Local::now().naive_local();
        crate::sky::falling(&kind, &self.model.weather).is_some() || crate::sky::season::season(&self.config.sky.season, now).is_some() || self.skies.iter().any(|s| s.sky.busy())
    }

    /// The skies follow the config: one per screen while anything's wanted, on the layer asked.
    pub(super) fn sync_sky(&mut self) {
        let wanted = self.sky_wanted();
        let over = self.config.sky.over_windows;
        let outputs: Vec<wl_output::WlOutput> = self.outputs.outputs().filter(|o| self.outputs.info(o).is_some_and(|i| self.wanted(&i.name.clone().unwrap_or_default()))).collect();
        let before = self.skies.len();
        self.skies.retain(|s| wanted && s.over == over && outputs.contains(&s.output));
        if self.skies.len() != before {
            log::debug!("sky: {} of {before} kept", self.skies.len());
        }
        if !wanted {
            return;
        }
        for output in outputs {
            if !self.skies.iter().any(|s| s.output == output) {
                self.add_sky(output, over);
            }
        }
        // Held (locked, or on battery when it mustn't run there): checked here, once a second,
        // rather than every frame
        let on_battery = self.model.battery.on_battery && !self.model.battery.charging;
        self.sky_held = crate::lock::running() || (on_battery && !self.config.sky.battery);
        if !self.sky_timer && !self.skies.is_empty() {
            self.sky_timer = true;
            let _ = self.handle.insert_source(Timer::from_duration(Duration::from_millis(16)), |_, _, app| match app.step_skies() {
                Some(next) => TimeoutAction::ToDuration(next),
                None => {
                    app.sky_timer = false;
                    TimeoutAction::Drop
                }
            });
        }
    }

    fn add_sky(&mut self, output: wl_output::WlOutput, over: bool) {
        let wl = self.compositor.create_surface(&self.qh);
        let mut surf = self.new_surf(wl.clone());
        surf.int_scale = self.outputs.info(&output).map_or(1, |i| i.scale_factor);
        let layer = self.layer_shell.create_layer_surface(&self.qh, wl.clone(), if over { Layer::Top } else { Layer::Bottom }, Some("asterism-sky"), Some(&output));
        layer.set_anchor(Anchor::all());
        // The whole screen, the bar's room too: snow falls past the bar
        layer.set_exclusive_zone(-1);
        layer.set_keyboard_interactivity(KeyboardInteractivity::None);
        layer.set_size(0, 0);
        if let Ok(region) = Region::new(&self.compositor) {
            wl.set_input_region(Some(region.wl_region()));
        }
        layer.commit();
        log::info!("sky on {}", self.outputs.info(&output).and_then(|i| i.name).unwrap_or_default());
        self.skies.push(SkySurface {
            surf,
            layer,
            output,
            over,
            sky: Sky::new(crate::transition::Chance::from_clock()),
            stepped: Instant::now(),
            pool: None,
            frames: Vec::new(),
            size: (0, 0),
            kept: Kept::default(),
            shown: Held::default(),
            workspace: None,
        });
    }

    pub(super) fn sky_configured(&mut self, index: usize, w: u32, h: u32) {
        let s = &mut self.skies[index];
        if w > 0 && h > 0 {
            s.surf.w = w as f32;
            s.surf.h = h as f32;
        }
        s.surf.configured = true;
        s.surf.frame_pending = false;
    }

    /// The pointer was seen here (over the wallpaper, a widget or the bar): it sweeps drifts.
    pub(super) fn sky_pointer(&mut self, output: &wl_output::WlOutput, x: f32, y: f32) {
        if self.skies.iter().any(|s| &s.output == output) {
            self.sky_seen = Some((output.clone(), (x, y), Instant::now()));
        }
    }

    /// The pointer left the shell's surfaces (onto a window): nothing settles on it there.
    pub(super) fn sky_pointer_left(&mut self) {
        self.sky_over = false;
    }

    /// A left button on the wallpaper (`press` true: down, else up), at (x, y) on `output`.
    pub(super) fn sky_button(&mut self, output: &wl_output::WlOutput, x: f32, y: f32, press: bool) {
        if !self.skies.iter().any(|s| &s.output == output) {
            self.sky_press = None;
            return;
        }
        if press {
            self.sky_press = Some(Press { output: output.clone(), from: (x, y), trail: vec![((x, y), Instant::now())] });
            return;
        }
        let Some(press) = self.sky_press.take() else { return };
        let kind = crate::sky::falling(&self.config.sky.kind, &self.model.weather).map(|(k, _)| k);
        let Some(s) = self.skies.iter_mut().find(|s| s.output == press.output) else { return };
        let dragged = (x - press.from.0).hypot(y - press.from.1) > 14.0;
        // How fast it was going as it was let go: over the last tenth of a second
        let now = Instant::now();
        let first = press.trail.iter().find(|(_, at)| now.duration_since(*at) < Duration::from_millis(110)).copied();
        match first {
            Some(((x0, y0), at)) if dragged => {
                let dt = now.duration_since(at).as_secs_f32().max(0.016);
                s.sky.throw(x, y, ((x - x0) / dt, (y - y0) / dt), kind);
            }
            _ if dragged => s.sky.throw(x, y, (0.0, 0.0), kind),
            _ => s.sky.puff(x, y),
        }
    }

    /// The pointer moved over the wallpaper while a press is held: its way, for the throw.
    pub(super) fn sky_drag(&mut self, x: f32, y: f32) {
        if let Some(press) = &mut self.sky_press {
            let now = Instant::now();
            press.trail.push(((x, y), now));
            press.trail.retain(|(_, at)| now.duration_since(*at) < Duration::from_millis(250));
        }
    }

    /// `msg sky …`: a kind, off, toggle, clear, or more / less of it.
    pub(super) fn sky_request(&mut self, what: &str) {
        let keys = vec!["sky".to_string(), "kind".to_string()];
        match what {
            "more" | "less" => {
                let now = self.config.sky.amount as i64;
                let next = if what == "more" { INTENSITIES.iter().copied().find(|&a| a > now).unwrap_or(300) } else { INTENSITIES.iter().rev().copied().find(|&a| a < now).unwrap_or(10) };
                self.set_setting(&["sky".to_string(), "amount".to_string()], &crate::settings::Value::Int(next));
            }
            "clear" => {
                for s in &mut self.skies {
                    s.sky.clear();
                }
            }
            "toggle" => {
                let on = !self.config.sky.kind.eq_ignore_ascii_case("off");
                let next = if on { "off".to_string() } else { self.sky_last.clone().unwrap_or_else(|| "snow".into()) };
                if on {
                    self.sky_last = Some(self.config.sky.kind.clone());
                }
                self.set_setting(&keys, &crate::settings::Value::Str(next));
            }
            kind => {
                if !self.config.sky.kind.eq_ignore_ascii_case("off") {
                    self.sky_last = Some(self.config.sky.kind.clone());
                }
                self.set_setting(&keys, &crate::settings::Value::Str(kind.to_string()));
            }
        }
        self.sync_sky();
    }

    /// Where things settle on this screen, and the workspace shown there.
    fn sky_ledges(&self, index: usize) -> (Vec<Ledge>, Option<i64>) {
        let s = &self.skies[index];
        let mut ledges = Vec::new();
        // The pointer, resting a moment over the wallpaper (or a widget, or the bar): a tiny
        // ledge at its tip, which sheds as soon as it moves
        if self.sky_over
            && let Some((output, (x, y), at)) = &self.sky_seen
            && output == &s.output
            && at.elapsed() > Duration::from_millis(700)
        {
            ledges.push(Ledge { key: POINTER, x: x - 1.0, y: y + 1.0, w: 9.0 });
        }
        if !s.over {
            // Under the windows, only the ground: their tops aren't in front of it
            return (ledges, None);
        }
        let info = self.outputs.info(&s.output);
        let name = info.as_ref().and_then(|i| i.name.clone()).unwrap_or_default();
        let origin = info.as_ref().and_then(|i| i.logical_position).unwrap_or((0, 0));
        let (w, _) = (s.surf.w, s.surf.h);
        let c = &self.model.compositor;
        let workspace = c.workspaces.iter().find(|ws| ws.output == name && ws.active);
        let niri = c.kind == crate::model::CompositorKind::Niri;
        for window in workspace.map(|ws| ws.windows.as_slice()).unwrap_or_default() {
            let Some((x, y, ww, _)) = window.rect else { continue };
            // niri says where floating windows are on the screen, in the screen's own terms;
            // tiled ones only by their column. Hyprland, all of them, in the whole layout's.
            let (x, y) = if niri {
                if !window.floating {
                    continue;
                }
                (x, y)
            } else {
                (x - origin.0 as f32, y - origin.1 as f32)
            };
            if y < 4.0 || x + ww < 0.0 || x > w {
                continue;
            }
            ledges.push(Ledge { key: window.id, x, y, w: ww });
        }
        // The dock's card, while it's out on this screen's foot
        if self.dock.output.as_ref() == Some(&s.output)
            && self.dock_geometry().edge == crate::dock::Edge::Bottom
            && let Some(index) = self.panel_index(PanelKind::Dock)
        {
            let dock = &self.panels[index].surf;
            if let Some(card) = dock.pieces.iter().find(|p| p.key == "dock.card" && p.opacity > 0.5) {
                let left = (s.surf.w - dock.w) / 2.0;
                let top = s.surf.h - dock.h;
                ledges.push(Ledge { key: DOCK, x: left + card.x, y: top + card.y, w: card.w });
            }
        }
        (ledges, workspace.map(|ws| ws.id))
    }

    /// The pets on this screen as the sky sees them.
    fn sky_walkers(&self, output: &wl_output::WlOutput) -> Vec<Walker> {
        let size = self.config.pet.size.clamp(70, 140) as f32 / 100.0;
        self.pets
            .iter()
            .enumerate()
            .filter(|(_, p)| &p.output == output)
            .map(|(i, p)| Walker { key: i, x: p.pet.x, y: p.pet.y, vx: p.pet.motion(), size: size * p.pet.species.scale() })
            .collect()
    }

    /// The real wind, in logical pixels a second, when what falls follows the weather.
    fn sky_wind(&self) -> Option<f32> {
        let w = &self.model.weather;
        if !self.config.sky.kind.eq_ignore_ascii_case("weather") || !w.available {
            return None;
        }
        let kmh = if w.wind_unit.contains("mph") { w.wind * 1.609 } else { w.wind };
        Some((kmh * 1.2).min(70.0))
    }

    /// Moves every sky on and draws those the compositor is ready for; says when to come back.
    fn step_skies(&mut self) -> Option<Duration> {
        if self.skies.is_empty() {
            return None;
        }
        let fps = self.config.sky.fps.clamp(10, 60) as f32;
        let on_battery = self.model.battery.on_battery && !self.model.battery.charging;
        let frame = if on_battery { 2.0 / fps } else { 1.0 / fps };
        if self.sky_held {
            return Some(Duration::from_secs(1));
        }
        let mut next: Option<f32> = None;
        let mut hits = Vec::new();
        for index in 0..self.skies.len() {
            let wait = self.draw_sky(index, frame, &mut hits);
            next = match (next, wait) {
                (Some(a), Some(b)) => Some(a.min(b)),
                (a, b) => a.or(b),
            };
        }
        // Pets a snowball hit jump and complain (and shake it off)
        for key in hits {
            if let Some(shown) = self.pets.get_mut(key) {
                shown.pet.hit();
            }
        }
        // Nothing moving anywhere: look again in a while (the config or the weather may change)
        Some(Duration::from_secs_f32(next.unwrap_or(1.0).clamp(0.008, 2.0)))
    }

    /// Steps and draws one sky, if its last frame has been shown; how soon it wants another.
    fn draw_sky(&mut self, index: usize, frame: f32, hits: &mut Vec<usize>) -> Option<f32> {
        let s = &self.skies[index];
        if !s.surf.configured {
            return Some(0.1);
        }
        let since = s.stepped.elapsed().as_secs_f32();
        if since + frame * 0.25 < frame {
            return Some(frame - since);
        }
        if s.surf.frame_pending {
            // Hidden, the compositor may not want one for a long while: a slow look
            return Some(frame.max(0.25));
        }
        let (ledges, workspace) = self.sky_ledges(index);
        let now = chrono::Local::now().naive_local();
        let floor = if self.theme.on_top || self.bar_hides() { s.surf.h } else { s.surf.h - self.theme.reserve() };
        let pointer = self.sky_seen.as_ref().filter(|(o, _, at)| o == &s.output && at.elapsed() < Duration::from_millis(120)).map(|(_, p, _)| *p);
        let sky = &self.config.sky;
        let world = World {
            size: (s.surf.w, s.surf.h),
            floor,
            ledges,
            falling: crate::sky::falling(&sky.kind, &self.model.weather),
            amount: sky.amount.clamp(10, 300) as f32 / 100.0,
            wind: self.sky_wind(),
            pointer,
            settle: sky.settle,
            melt: sky.melt,
            season: crate::sky::season::season(&sky.season, now),
            now,
            walkers: self.sky_walkers(&s.output),
        };
        let opacity = sky.opacity.clamp(10, 100) as f32 / 100.0;
        let scale = s.surf.scale();
        let size = ((s.surf.w * scale).round() as i32, (s.surf.h * scale).round() as i32);
        if size.0 <= 0 || size.1 <= 0 {
            return Some(0.1);
        }
        let qh = self.qh.clone();
        if self.skies[index].size != size || self.skies[index].pool.is_none() {
            let pool = SlotPool::new((size.0 * size.1 * 4) as usize * 2, &self.shm).ok();
            let s = &mut self.skies[index];
            s.frames.clear();
            s.pool = pool;
            s.size = size;
            s.shown = Held::default();
        }
        let s = &mut self.skies[index];
        let SkySurface { surf, pool: Some(pool), frames, sky, kept, shown, stepped, workspace: shown_ws, .. } = s else { return Some(1.0) };
        // A buffer the compositor has let go of, or a new one while there are fewer than two
        let free = frames.iter().position(|(b, _)| b.canvas(pool).is_some());
        let chosen = match free {
            Some(i) => i,
            None if frames.len() < 2 => {
                let Ok((buffer, bytes)) = pool.create_buffer(size.0, size.1, size.0 * 4, wl_shm::Format::Argb8888) else { return Some(1.0) };
                // A slot can hold what an earlier buffer left
                bytes.fill(0);
                frames.push((buffer, Held::default()));
                frames.len() - 1
            }
            None => return Some(frame),
        };
        let dt = stepped.elapsed().as_secs_f32();
        *stepped = Instant::now();
        // Another workspace: the windows there start bare, and the last ones' snow just goes
        let quietly = *shown_ws != workspace;
        *shown_ws = workspace;
        sky.set_ledges(&world.ledges, quietly);
        sky.step(dt, &world);
        hits.extend(sky.take_hits());
        let (buffer, held) = &mut frames[chosen];
        let Some(bytes) = buffer.canvas(pool) else { return Some(frame) };
        let changed = sky.paint(bytes, size, scale, opacity, &world, kept, held, shown);
        let wait = sky.delay(frame);
        let Some(wl) = surf.wl.clone() else { return wait };
        if !changed.any() && wait.is_none() {
            return None;
        }
        if let Some(viewport) = &surf.viewport {
            wl.set_buffer_scale(1);
            viewport.set_destination(surf.w.round() as i32, surf.h.round() as i32);
        } else {
            wl.set_buffer_scale(surf.int_scale.max(1));
        }
        for (x, y, w, h) in changed.rects(size.0, size.1) {
            wl.damage_buffer(x, y, w, h);
        }
        wl.frame(&qh, FrameCallbackData(wl.clone()));
        surf.frame_pending = true;
        if buffer.attach_to(&wl).is_err() {
            return wait;
        }
        wl.commit();
        wait
    }
}
