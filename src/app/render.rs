//! Drawing a frame: the bar and menus composed from their pieces with damage tracking, and
//! presenting buffers to the compositor.

use super::*;

/// The bar for one output, drawn into a new canvas.
/// Returns the part of the canvas that changed, or nothing if nothing did.
#[allow(clippy::too_many_arguments)]
pub fn render_bar(surf: &mut Surf, painter: &mut Painter, t: &Theme, model: &Model, config: &Config, tools: &[Tool], marquee: &HashMap<String, f32>, output: &str, output_width: f32, arrange: Option<&bar::Arranging>, placed: &mut bar::Placed, ground: Option<&crate::theme::Ground>, out: bool) -> Option<Damage> {
    surf.dirty = false;
    surf.anim.begin();
    let (now, width, hovered_key) = (chrono::Local::now(), surf.w, surf.hovered.clone());
    let build = |theme: &Theme, text: &mut crate::render::text::Text, anim: &mut Animator| {
        bar::Ctx { model, config, theme, tools, text, anim, output, hovered: hovered_key.as_deref(), now, width, marquee, squeeze: 0.0, arrange }.build()
    };
    let Layout { mut pieces, regions, placed: now_placed } = build(t, &mut painter.text, &mut surf.anim);
    *placed = now_placed;
    // A bare bar that hides comes out over windows, not the wallpaper: it stands on a strip then
    let backed = config.autohide && t.style == BarStyle::Transparent;
    let ground = if backed { None } else { ground };
    // A bare bar stands on the wallpaper, which may be light in places and dark in others (a
    // moon in the middle of a night sky): each item takes the ink that reads on what's under it
    let offset = ((output_width - surf.w) / 2.0).max(0.0);
    let across = output_width.max(1.0);
    // (`swapped`: the ground doesn't suit the scheme, so the other scheme's ink)
    let swapped = |x: f32, w: f32| t.style == BarStyle::Transparent && ground.is_some_and(|g| g.light((x + offset) / across, (x + w + offset) / across) != t.light);
    let mut light: Vec<bool> = pieces.iter().map(|p| swapped(p.x, p.w)).collect();
    if light.contains(&true) {
        let Layout { pieces: lit, .. } = build(t.other(), &mut painter.text, &mut surf.anim);
        if lit.len() == pieces.len() && lit.iter().zip(&pieces).all(|(a, b)| a.key == b.key) {
            for (i, piece) in lit.into_iter().enumerate() {
                if light[i] {
                    pieces[i] = piece;
                }
            }
        } else {
            light.fill(false);
        }
    }

    // What the bar stands on: the frame's top edge, a floating surface, pills, or nothing
    let mut all = Vec::with_capacity(pieces.len() + 4);
    let surface = |key: String, x: f32, y: f32, w: f32, h: f32, radius: f32| {
        let mut piece = Piece::new(key, w, h);
        piece.x = x;
        piece.y = y;
        piece.prims.push(Prim::Rect { x: 0.0, y: 0.0, w, h, radius, color: t.surface });
        piece
    };
    match if backed { BarStyle::Line } else { t.style } {
        BarStyle::Line => {
            // A solid strip with a hairline along its inner edge
            let (y, h) = (t.line(), t.bar_height);
            let mut piece = Piece::new(format!("line.{}", surf.w), surf.w, h);
            piece.y = y;
            piece.prims.push(Prim::Rect { x: 0.0, y: 0.0, w: surf.w, h, radius: 0.0, color: t.surface });
            let edge = if t.on_top { h - 1.0 } else { 0.0 };
            piece.prims.push(Prim::Rect { x: 0.0, y: edge, w: surf.w, h: 1.0, radius: 0.0, color: t.hairline() });
            all.push(piece);
        }
        BarStyle::Frame => {
            // The strip, and the frame's rounded inner corners under it at each end
            let r = t.frame_radius.min(t.glow_room);
            let strip = if t.on_top { (0.0, t.reserve()) } else { (t.line(), t.reserve()) };
            let mut piece = Piece::new(format!("frame.top.{}", surf.w), surf.w, t.surface_height());
            piece.prims.push(Prim::Rect { x: 0.0, y: strip.0, w: surf.w, h: strip.1, radius: 0.0, color: t.surface });
            let edge = if t.on_top { strip.1 } else { strip.0 };
            let dy = if t.on_top { 1.0 } else { -1.0 };
            let inset = (t.frame - (output_width - surf.w) / 2.0).max(0.0);
            piece.prims.push(Prim::Fillet { x: inset, y: edge, r, dx: 1.0, dy, color: t.surface });
            piece.prims.push(Prim::Fillet { x: surf.w - inset, y: edge, r, dx: -1.0, dy, color: t.surface });
            if inset > 0.0 {
                piece.prims.push(Prim::Rect { x: 0.0, y: if t.on_top { edge } else { edge - r }, w: inset, h: r, radius: 0.0, color: t.surface });
                piece.prims.push(Prim::Rect { x: surf.w - inset, y: if t.on_top { edge } else { edge - r }, w: inset, h: r, radius: 0.0, color: t.surface });
            }
            all.push(piece);
        }
        BarStyle::Islands => {
            let pad = (t.bar_height * 0.35).round();
            for (i, (x0, x1)) in regions.iter().enumerate() {
                all.push(surface(format!("island.{i}.{}", (x1 - x0).round()), x0 - pad, t.line(), x1 - x0 + pad * 2.0, t.bar_height, t.bar_height / 2.0));
            }
        }
        BarStyle::Floating => all.push(surface(format!("floating.{}", surf.w), 8.0, t.line(), surf.w - 16.0, t.bar_height, 14.0)),
        BarStyle::Transparent => {}
    }
    // Which ink each piece is in, by its place in `all`
    let mut inks: Vec<bool> = vec![false; all.len()];
    inks.extend(&light);
    all.extend(pieces);

    // What the pointer is on gets its name written just off the bar
    let label = surf.target.as_ref().map(|(x, label, app)| (*x, label.clone(), model.app_icons.get(app).cloned().flatten())).or_else(|| {
        let hovered = surf.hovered.as_deref()?;
        let piece = all.iter().find(|p| p.key == hovered)?;
        Some((piece.x + piece.w / 2.0, piece.label.clone()?, None))
    });
    if let Some((cx, text, icon)) = label {
        let font = Font::new(t.text - 1.0);
        let (tw, th) = painter.text.measure(&text, font);
        let room = if icon.is_some() { 24.0 } else { 0.0 };
        // A small tooltip pill just off the bar
        let (w, h) = (tw + room + 20.0, th + 6.0);
        let mut piece = Piece::new("hover.label", w, h);
        piece.x = (cx - w / 2.0).clamp(t.frame + 4.0, (surf.w - w - t.frame - 4.0).max(4.0)).round();
        piece.y = if t.on_top { t.line() + t.bar_height + 4.0 } else { t.line() - h - 4.0 };
        // The pill is in the ink of the ground it's over, like the bar's items
        let lit = swapped(piece.x, w);
        let ink = if lit { t.other() } else { t };
        piece.prims.push(Prim::Rect { x: 0.0, y: 0.0, w, h, radius: h / 2.0, color: ink.container_highest });
        if let Some(image) = icon {
            piece.prims.push(Prim::Image { x: 10.0, y: (h - 16.0) / 2.0, w: 16.0, h: 16.0, image, tint: None, radius: 0.0 });
        }
        piece.prims.push(Prim::Text { x: 10.0 + room, y: 3.0, text, font, color: ink.color_text });
        piece.opacity = surf.anim.value_from("hover.label", 0.0, 1.0, t.fast, Ease::OutCubic);
        all.push(piece);
        inks.push(lit);
    }

    // The bar settles in when it starts, and slides off its edge when it hides
    let seen = surf.anim.value_from("bar.seen", 0.0, 1.0, t.normal * 1.5, Ease::OutCubic);
    let shown = surf.anim.value("bar.out", if out { 1.0 } else { 0.0 }, t.normal, Ease::OutCubic);
    let away = (1.0 - shown) * t.surface_height();
    let lift_y = (1.0 - seen) * if t.on_top { -8.0 } else { 8.0 } + if t.on_top { -away } else { away };
    let seen = seen * shown;
    if !out && shown < 0.02 {
        all.clear();
        inks.clear();
    }
    let scale = surf.scale();
    let hovered = surf.hovered.clone();
    let pressed = surf.pressed.clone();
    // Under the pointer: a short accent underline that widens in, full width while pressed
    let stars: Vec<(f32, f32, f32)> = all
        .iter()
        .enumerate()
        .filter(|(_, p)| p.lift)
        .map(|(i, p)| {
            let target = if pressed.as_deref() == Some(p.key.as_str()) {
                1.6
            } else if hovered.as_deref() == Some(p.key.as_str()) {
                1.0
            } else {
                0.0
            };
            let alpha = surf.anim.value(&format!("{}.state", p.key), target, t.fast, Ease::OutCubic);
            (i as f32, 0.0, alpha)
        })
        .filter(|s| s.2 > 0.01)
        .collect();
    let lifts: Vec<f32> = all
        .iter()
        .map(|p| {
            if !p.lift {
                return 1.0;
            }
            let _ = (&pressed, &hovered);
            1.0
        })
        .collect();
    surf.anim.end();

    let (cw, ch) = ((surf.w * scale).ceil().max(1.0) as u32, (surf.h * scale).ceil().max(1.0) as u32);
    let entries: Vec<Entry> = all
        .iter()
        .zip(&lifts)
        .map(|(p, lift)| Entry {
            key: p.key.clone(),
            hash: p.content_hash(scale),
            bounds: {
                // Room for the hover underline under it
                let b = bounds(p, *lift, lift_y, scale);
                let grow = if p.lift { (11.0 * scale).ceil() as i32 } else { 0 };
                (b.0 - grow, b.1 - grow, b.2 + grow * 2, b.3 + grow * 2)
            },
            look: (lift.to_bits(), (p.opacity * seen).to_bits()),
        })
        .collect();
    let star_marks: Vec<(i32, i32, i32)> = stars.iter().map(|(x, y, a)| ((*x * 4.0) as i32, ((*y + lift_y) * 4.0) as i32, (*a * 255.0) as i32)).collect();
    surf.wants_frames = surf.anim.moving();

    // Only what changed gets painted again, when that's a small part of the bar
    let mut damage: Option<Damage> = None;
    let reuse = match &surf.last {
        Some(last)
            if last.canvas.width() == cw
                && last.canvas.height() == ch
                && last.stars == star_marks
                && last.entries.len() == entries.len()
                && last.entries.iter().zip(&entries).all(|(a, b)| a.key == b.key) =>
        {
            for (old, new) in last.entries.iter().zip(&entries) {
                if old != new {
                    damage = Some(union(damage, old.bounds));
                    damage = Some(union(damage, new.bounds));
                }
            }
            true
        }
        _ => false,
    };
    painter.forget(surf.id, &all);
    let full = (0, 0, cw as i32, ch as i32);
    let region = if reuse {
        match damage {
            // Nothing moved: nothing to send
            None => {
                surf.pieces = all;
                return None;
            }
            Some(d) if (d.2 as i64 * d.3 as i64) < (cw as i64 * ch as i64) * 2 / 5 => {
                let x0 = d.0.clamp(0, cw as i32);
                let y0 = d.1.clamp(0, ch as i32);
                let x1 = (d.0 + d.2).clamp(0, cw as i32);
                let y1 = (d.1 + d.3).clamp(0, ch as i32);
                (x0, y0, x1 - x0, y1 - y0)
            }
            Some(_) => full,
        }
    } else {
        full
    };
    if region.2 <= 0 || region.3 <= 0 {
        surf.pieces = all;
        return None;
    }

    let mut patch = Pixmap::new(region.2 as u32, region.3 as u32)?;
    let origin = (region.0 as f32, region.1 as f32);
    for (i, ((piece, lift), entry)) in all.iter().zip(&lifts).zip(&entries).enumerate() {
        if !overlaps(entry.bounds, region) {
            continue;
        }
        let ink = if inks.get(i).copied().unwrap_or(false) { t.other() } else { t };
        if let Some((_, _, amount)) = stars.iter().find(|s| s.0 as usize == i) {
            let prim = underline(ink, piece, *amount, lift_y);
            painter.draw(&mut patch, ink, &[prim], -origin.0 / scale, -origin.1 / scale, scale);
        }
        compose(&mut patch, painter, surf.id, piece, ink, scale, *lift, seen, lift_y, origin);
    }
    let mut canvas = match surf.last.take() {
        Some(last) if region != full => last.canvas,
        _ => Pixmap::new(cw, ch)?,
    };
    // The patch replaces that part of the canvas
    let (row, stride) = (region.2 as usize * 4, cw as usize * 4);
    let (data, from) = (canvas.data_mut(), patch.data());
    for line in 0..region.3 as usize {
        let at = (region.1 as usize + line) * stride + region.0 as usize * 4;
        data[at..at + row].copy_from_slice(&from[line * row..(line + 1) * row]);
    }
    surf.last = Some(LastFrame { canvas, entries, stars: star_marks });
    surf.pieces = all;
    Some(region)
}

/// The mark under a bar item the pointer is on: it grows out from the middle as `amount` goes
/// 0 → 1, and spans the item at 1.6 (pressed). It sits on the bar's inner edge.
pub(super) fn underline(t: &Theme, piece: &Piece, amount: f32, lift_y: f32) -> Prim {
    let span = (piece.w * (0.35 + 0.4 * amount.min(1.0)) + (amount - 1.0).max(0.0) * piece.w * 0.4).clamp(8.0, piece.w + 6.0);
    let edge = if t.on_top { t.line() + t.bar_height - 3.0 } else { t.line() + 1.0 };
    let y = edge.min(piece.y + piece.h + 8.0).max(piece.y - 10.0) + lift_y;
    Prim::Rect { x: piece.x + (piece.w - span) / 2.0, y, w: span, h: 2.0, radius: 1.0, color: t.primary.alpha(amount.min(1.0)) }
}

/// An open menu, drawn into a new canvas. Its pieces are placed on the card, the card
/// inside the room left for its halos. A menu taller than its card scrolls: the content slides
/// inside, fading where it's cut, with ETEA's thread-and-star scroll bar beside it.
/// How far a pressed button, tile or switch sinks in.
pub(super) const DIP: f32 = 0.96;

/// Whether a piece sinks in while pressed: something small you click (a button, a tile, a
/// switch). Rows light up instead, and big things (a whole card, a catcher) stay put.
pub(super) fn dips(p: &Piece) -> bool {
    p.actions.left.is_some() && !p.highlight && !p.lift && p.w < 480.0 && p.w * p.h < 160_000.0
}

pub fn render_popup(surf: &mut Surf, mut pieces: Vec<Piece>, painter: &mut Painter, t: &Theme, scroll: Option<Scroll>) -> Option<Damage> {
    let hovered = surf.hovered.clone();
    let pressed = surf.pressed.clone();
    let focus = surf.focus.clone();
    let on = |key: &str| hovered.as_deref() == Some(key) || focus.as_deref() == Some(key);
    let offset = match scroll {
        Some(s) => surf.anim.value("popup.scroll", s.offset, t.fast, Ease::OutCubic),
        None => 0.0,
    };
    for piece in &mut pieces {
        piece.x += POPUP_MARGIN;
        piece.y += POPUP_MARGIN;
        if piece.key != "card" {
            piece.y -= offset;
        }
    }
    // Content stays clear of the card's ink edge
    surf.visible = scroll.map(|s| (POPUP_MARGIN + 9.0, POPUP_MARGIN + s.view - 9.0));
    let lifts: Vec<f32> = pieces
        .iter()
        .map(|p| {
            if dips(p) {
                let pressing = pressed.as_deref() == Some(p.key.as_str());
                return surf.anim.value(&format!("{}.press", p.key), if pressing { DIP } else { 1.0 }, t.fast * 0.6, Ease::OutCubic);
            }
            if !p.lift {
                return 1.0;
            }
            let target = 1.0;
            surf.anim.value(&format!("{}.lift", p.key), target, t.fast, Ease::Expressive)
        })
        .collect();
    let glows: Vec<f32> = pieces
        .iter()
        .map(|p| {
            // Rows light up, more while pressed; a reachable piece that isn't a row shows the
            // keyboard with its star
            let lit = on(&p.key) && (p.highlight || p.lift || focus.as_deref() == Some(p.key.as_str()));
            let pressing = pressed.as_deref() == Some(p.key.as_str()) && (p.highlight || p.lift);
            surf.anim.value(&format!("{}.hl", p.key), if pressing { 1.6 } else if lit { 1.0 } else { 0.0 }, t.fast, Ease::OutCubic)
        })
        .collect();
    let opened = surf.anim.value_from("popup.open", 0.0, 1.0, t.normal, Ease::OutCubic);
    surf.anim.end();
    let scale = surf.scale();
    let (cw, ch) = ((surf.w * scale).ceil().max(1.0) as u32, (surf.h * scale).ceil().max(1.0) as u32);
    let mut canvas = Pixmap::new(cw, ch)?;
    // A drawer hangs still from the frame; a floating card drops in a little
    let rise = if t.framed() { 0.0 } else { (1.0 - opened) * if t.on_top { -6.0 } else { 6.0 } };
    // The card under everything; the content on a layer of its own when it has to be cut
    let mut content = if scroll.is_some() { Pixmap::new(cw, ch) } else { None };
    for ((piece, lift), glow) in pieces.iter().zip(&lifts).zip(&glows) {
        let layer = if piece.key == "card" { &mut canvas } else { content.as_mut().unwrap_or(&mut canvas) };
        if *glow > 0.01 {
            let prim = Prim::Rect { x: piece.x - 4.0, y: piece.y + rise, w: piece.w + 8.0, h: piece.h, radius: t.round(10.0), color: t.state_layer(*glow) };
            painter.draw(layer, t, &[prim], 0.0, 0.0, scale);
        }
        compose(layer, painter, surf.id, piece, t, scale, *lift, opened, rise, (0.0, 0.0));
    }
    if let (Some(mut content), Some(s), Some((top, bottom))) = (content, scroll, surf.visible) {
        // Fade where the content is cut, only on a side with more to see
        let max = (s.content - s.view).max(0.0);
        let (fade_top, fade_bottom) = (offset.min(18.0), (max - offset).min(18.0));
        let row_bytes = cw as usize * 4;
        for (row, line) in content.data_mut().chunks_exact_mut(row_bytes).enumerate() {
            let y = (row as f32 + 0.5) / scale;
            let ramp = |distance: f32, fade: f32| if fade < 0.5 { if distance >= 0.0 { 1.0 } else { 0.0 } } else { (distance / fade).clamp(0.0, 1.0) };
            let alpha = ramp(y - top, fade_top).min(ramp(bottom - y, fade_bottom));
            if alpha >= 1.0 {
                continue;
            }
            let keep = (alpha * 256.0) as u32;
            for byte in line.iter_mut() {
                *byte = ((*byte as u32 * keep) >> 8) as u8;
            }
        }
        crate::render::blend_over(&mut canvas, &content, 0, 0, 1.0);

        // The scroll bar: a faint thread, a lit stroke for what shows, a star in its middle
        let x = surf.w - POPUP_MARGIN - 9.0;
        let (start, end) = (top + 8.0, bottom - 8.0);
        let track = (end - start).max(1.0);
        let thumb = (track * s.view / s.content).max(track * 0.08);
        let at = start + if max > 0.0 { offset / max } else { 0.0 } * (track - thumb);
        let prims = [
            Prim::Rect { x: x - 2.0, y: at + rise, w: 4.0, h: thumb, radius: 2.0, color: t.outline },
        ];
        painter.draw(&mut canvas, t, &prims, 0.0, 0.0, scale);
    }
    painter.forget(surf.id, &pieces);
    surf.wants_frames = surf.anim.moving();
    surf.pieces = pieces;
    let full = (0, 0, canvas.width() as i32, canvas.height() as i32);
    surf.last = Some(LastFrame { canvas, entries: Vec::new(), stars: Vec::new() });
    Some(full)
}

/// Puts a piece's picture on the canvas, grown around its middle by `lift`.
#[allow(clippy::too_many_arguments)]
pub(super) fn compose(canvas: &mut Pixmap, painter: &mut Painter, surface: u32, piece: &Piece, theme: &Theme, scale: f32, lift: f32, opacity: f32, shift_y: f32, origin: (f32, f32)) {
    let Some((picture, room)) = painter.piece(surface, piece, theme, scale) else { return };
    let (cx, cy) = ((piece.x + piece.w / 2.0) * scale - origin.0, (piece.y + piece.h / 2.0 + shift_y) * scale - origin.1);
    let x = ((piece.x - room) * scale).round() - origin.0;
    let y = ((piece.y - room + shift_y) * scale).round() - origin.1;
    let opacity = (piece.opacity * opacity).clamp(0.0, 1.0);
    if (lift - 1.0).abs() < 0.001 {
        crate::render::blend_over(canvas, &picture, x as i32, y as i32, opacity);
        return;
    }
    let transform = Transform::from_translate(cx, cy).pre_scale(lift, lift).pre_translate(x - cx, y - cy);
    let paint = PixmapPaint {
        opacity,
        quality: tiny_skia::FilterQuality::Bilinear,
        ..Default::default()
    };
    canvas.draw_pixmap(0, 0, picture.as_ref().as_ref(), &paint, transform, None);
}

/// Swaps red and blue: tiny-skia is RGBA, wl_shm's ARGB8888 is BGRA in memory.
pub(super) fn to_bgra(dst: &mut [u8], src: &[u8]) {
    for (d, s) in dst.as_chunks_mut::<4>().0.iter_mut().zip(src.as_chunks::<4>().0) {
        let v = u32::from_le_bytes([s[0], s[1], s[2], s[3]]);
        let swapped = (v & 0xff00_ff00) | ((v & 0xff) << 16) | ((v >> 16) & 0xff);
        d.copy_from_slice(&swapped.to_le_bytes());
    }
}

/// A buffer this big or bigger comes from its surface's own pool, not the shared one: the shared
/// pool never shrinks, so one full-screen panel opened once would keep tens of megabytes for good.
pub(super) const BIG_BUFFER: usize = 1 << 20;

/// Hands a finished canvas to the compositor. The previous buffer is used again when the
/// compositor is done with it: only what changed is copied in. Big surfaces draw from a pool of
/// their own (two buffers at most), which goes when they do.
pub(super) fn present(surf: &mut Surf, damage: Damage, shared: &mut SlotPool, qh: &QueueHandle<App>) {
    let Some(canvas) = surf.last.as_ref().map(|l| &l.canvas) else { return };
    let bytes = canvas.width() as usize * canvas.height() as usize * 4;
    if bytes < BIG_BUFFER {
        surf.own_pool = None;
        return present_from(surf, damage, shared, qh, 3);
    }
    let own = surf.own_pool.take().or_else(|| {
        let wl_shm = surf.shm.clone()?;
        SlotPool::new(bytes * 2, &smithay_client_toolkit::shm::Shm::from(wl_shm)).ok()
    });
    match own {
        Some(mut pool) => {
            present_from(surf, damage, &mut pool, qh, 2);
            surf.own_pool = Some(pool);
        }
        None => present_from(surf, damage, shared, qh, 3),
    }
}

pub(super) fn present_from(surf: &mut Surf, damage: Damage, pool: &mut SlotPool, qh: &QueueHandle<App>, keep: usize) {
    let Some(wl) = surf.wl.clone() else { return };
    let Some(canvas) = surf.last.as_ref().map(|l| &l.canvas) else { return };
    let (w, h) = (canvas.width() as i32, canvas.height() as i32);
    surf.buffers.retain(|(b, _)| b.height() == h && b.stride() == w * 4);
    for (_, stale) in &mut surf.buffers {
        *stale = Some(union(*stale, damage));
    }
    let stride = w as usize * 4;
    let mut chosen = None;
    for (index, (buffer, stale)) in surf.buffers.iter_mut().enumerate() {
        let Some(bytes) = buffer.canvas(pool) else { continue };
        if let Some(region) = stale.take() {
            let (x0, y0) = (region.0.clamp(0, w) as usize, region.1.clamp(0, h) as usize);
            let (x1, y1) = ((region.0 + region.2).clamp(0, w) as usize, (region.1 + region.3).clamp(0, h) as usize);
            for row in y0..y1 {
                let span = row * stride + x0 * 4..row * stride + x1 * 4;
                to_bgra(&mut bytes[span.clone()], &canvas.data()[span]);
            }
        }
        chosen = Some(index);
        break;
    }
    let chosen = match chosen {
        Some(index) => index,
        None => {
            // All still with the compositor: a new one, with the whole frame
            let Ok((buffer, bytes)) = pool.create_buffer(w, h, w * 4, wl_shm::Format::Argb8888) else {
                log::warn!("no buffer for a {w}×{h} surface");
                return;
            };
            to_bgra(bytes, canvas.data());
            if surf.buffers.len() >= keep {
                surf.buffers.remove(0);
            }
            surf.buffers.push((buffer, None));
            surf.buffers.len() - 1
        }
    };
    let buffer = &surf.buffers[chosen].0;
    if let Some(viewport) = &surf.viewport {
        wl.set_buffer_scale(1);
        viewport.set_destination(surf.w.round() as i32, surf.h.round() as i32);
    } else {
        wl.set_buffer_scale(surf.int_scale.max(1));
    }
    wl.damage_buffer(damage.0, damage.1, damage.2, damage.3);
    wl.frame(qh, FrameCallbackData(wl.clone()));
    surf.frame_pending = true;
    if buffer.attach_to(&wl).is_err() {
        return;
    }
    wl.commit();
}
