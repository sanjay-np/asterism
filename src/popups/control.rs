//! The control centre: quick tiles, levels, music, notifications and the session.

use super::*;

// ---------------------------------------------------------------- the control centre

pub const CONTROL_WIDTH: f32 = 400.0;
pub(super) const TILE_H: f32 = 58.0;

/// A quick tile: an icon in a little sky, its name and its state, lit when on.
pub(super) struct Tile {
    key: &'static str,
    icon: &'static str,
    label: &'static str,
    detail: String,
    on: bool,
    action: Option<Action>,
}

/// A rounded box with a hairline edge, filled with `fill` inside.
pub(super) fn outlined(piece: &mut Piece, t: &Theme, w: f32, h: f32, radius: f32, fill: Rgba) {
    piece.prims.push(Prim::Rect { x: 0.0, y: 0.0, w, h, radius, color: t.hairline() });
    piece.prims.push(Prim::Rect { x: 1.0, y: 1.0, w: w - 2.0, h: h - 2.0, radius: (radius - 1.0).max(0.0), color: fill });
}

pub(super) fn tiles(col: &mut Col, tiles: Vec<Tile>) {
    let t = col.theme();
    let gap = 10.0;
    let w = ((col.w - gap) / 2.0).floor();
    let font = Font::new(t.text).weight(500);
    let small = Font::new(t.text - 2.0);
    let (_, lh) = col.ctx.text.measure("Ag", font);
    let (_, sh) = col.ctx.text.measure("Ag", small);
    for (i, tile) in tiles.into_iter().enumerate() {
        let glide = col.ctx.anim.value(&format!("tile.{}", tile.key), if tile.on { 1.0 } else { 0.0 }, t.normal, Ease::OutCubic);
        let mut piece = Piece::new(format!("tile.{}", tile.key), w, TILE_H);
        // Off: just a hairline outline. On: filled, the icon in an accent disc
        let ink = t.color_text.mix(t.on_primary_container, glide);
        outlined(&mut piece, t, w, TILE_H, t.round(14.0), t.card_deep.mix(t.primary_container, glide));
        if glide > 0.01 {
            piece.prims.push(Prim::Rect { x: 10.0, y: 11.0, w: 36.0, h: 36.0, radius: 18.0, color: t.primary.alpha(glide) });
        }
        piece.prims.push(Prim::Icon { x: 18.0, y: 19.0, size: 20.0, name: tile.icon.into(), color: t.color_soft.mix(t.on_primary, glide) });
        let room = w - 58.0 - 8.0;
        let top = (TILE_H - lh - sh) / 2.0;
        piece.prims.push(Prim::Text { x: 56.0, y: top, text: crate::bar::Ctx::ellipsize_with(col.ctx.text, tr(tile.label), font, room), font, color: ink });
        let detail = crate::bar::Ctx::ellipsize_with(col.ctx.text, tr(&tile.detail), small, room);
        piece.prims.push(Prim::Text { x: 56.0, y: top + lh - 2.0, text: detail, font: small, color: ink.fade(0.75) });
        piece.pad = 4.0;
        piece.highlight = true;
        piece.actions.left = tile.action;
        piece.x = PAD + (i % 2) as f32 * (w + gap);
        piece.y = col.y + (i / 2) as f32 * (TILE_H + gap);
        col.pieces.push(piece);
    }
    let count = col.pieces.iter().filter(|p| p.key.starts_with("tile.")).count();
    let rows = count.div_ceil(2) as f32;
    col.gap(rows * (TILE_H + gap) + 4.0);
}

/// What's playing, in one strip: cover, title and artist, and the three buttons.
pub(super) fn now_playing(col: &mut Col) {
    let t = col.theme();
    let model = col.ctx.model;
    let Some(player) = model.media.player() else { return };
    let h = 56.0;
    let mut strip = Piece::new("control.media", col.w, h);
    outlined(&mut strip, t, col.w, h, 14.0, t.card_deep);
    match model.art.get(&player.art_url) {
        Some(image) => strip.prims.push(Prim::Image { x: 8.0, y: 8.0, w: 40.0, h: 40.0, image: image.clone(), tint: None, radius: t.round(10.0) }),
        None => {
            if !player.art_url.is_empty() && !col.ctx.requested.contains(&player.art_url) {
                col.ctx.requests.push(Command::FetchArt(player.art_url.clone()));
            }
            strip.prims.push(Prim::Icon { x: 16.0, y: 16.0, size: 24.0, name: "music".into(), color: t.color_soft });
        }
    }
    let font = Font::new(t.text).weight(500);
    let small = Font::new(t.text - 2.0);
    let room = col.w - 56.0 - 110.0;
    let (_, lh) = col.ctx.text.measure("Ag", font);
    let (_, sh) = col.ctx.text.measure("Ag", small);
    let top = (h - lh - sh) / 2.0;
    let title = crate::bar::Ctx::ellipsize_with(col.ctx.text, &player.title, font, room);
    let artist = crate::bar::Ctx::ellipsize_with(col.ctx.text, &player.artist, small, room);
    strip.prims.push(Prim::Text { x: 58.0, y: top, text: title, font, color: t.color_text });
    strip.prims.push(Prim::Text { x: 58.0, y: top + lh - 2.0, text: artist, font: small, color: t.color_soft });
    strip.x = PAD;
    strip.y = col.y;
    strip.actions.right = send(Command::MediaPlayPause(player.bus.clone()));
    col.pieces.push(strip);
    let buttons: [(&str, Option<Action>); 3] = [
        ("skip-back", player.can_previous.then(|| Action::Send(Command::MediaPrevious(player.bus.clone())))),
        (if player.playing { "pause" } else { "play" }, Some(Action::Send(Command::MediaPlayPause(player.bus.clone())))),
        ("skip-forward", player.can_next.then(|| Action::Send(Command::MediaNext(player.bus.clone())))),
    ];
    for (i, (icon, action)) in buttons.into_iter().enumerate() {
        let mut button = Piece::new(format!("control.media.{icon}"), 28.0, 28.0);
        let dim = if action.is_some() { 1.0 } else { 0.35 };
        button.prims.push(Prim::Icon { x: 4.0, y: 4.0, size: 20.0, name: icon.into(), color: t.color_text.fade(dim) });
        button.actions.left = action;
        button.lift = true;
        button.pad = 6.0;
        button.x = PAD + col.w - 104.0 + i as f32 * 34.0;
        button.y = col.y + (h - 28.0) / 2.0;
        col.pieces.push(button);
    }
    col.gap(h + 10.0);
}

/// The control centre: the time, quick tiles, levels, music, notifications and the session,
/// as tall as `room` allows (older notifications give way first).
pub fn control(ctx: &mut Ctx<'_>, room: f32) -> Built {
    let w = CONTROL_WIDTH;
    let mut col = Col { ctx, pieces: Vec::new(), y: PAD, w: w - PAD * 2.0 };
    let t = col.theme();
    let model = col.ctx.model;

    // The time, big, and the day
    let now = col.ctx.now;
    let big = Font::new(t.text + 16.0).weight(500).tnum();
    let small = Font::new(t.text - 1.0);
    let time = now.format(if col.ctx.config.clock.hours24 { "%H:%M" } else { "%-I:%M %p" }).to_string();
    let (_, bh) = col.ctx.text.measure(&time, big);
    let (_, sh) = col.ctx.text.measure("Ag", small);
    let mut header = Piece::new("control.time", col.w, bh + sh);
    header.prims.push(Prim::Text { x: 0.0, y: 0.0, text: time, font: big, color: t.color_text });
    header.prims.push(Prim::Text { x: 2.0, y: bh - 4.0, text: crate::i18n::date(&now, "%A, %B %-d"), font: small, color: t.color_soft });
    if model.battery.present {
        let line = battery_line(&model.battery);
        let (lw, _) = col.ctx.text.measure(&line, small);
        header.prims.push(Prim::Text { x: col.w - lw, y: 8.0, text: line, font: small, color: t.color_soft });
    }
    header.glow = true;
    let header_h = bh + sh;
    col.push(header, header_h + 12.0);

    // Quick tiles
    let mut list = Vec::new();
    let n = &model.network;
    if n.available {
        let detail = if !n.wifi_enabled { "Off".to_string() } else if n.kind == "wifi" { n.name.clone() } else if n.kind.is_empty() { "Not connected".into() } else { n.name.clone() };
        list.push(Tile { key: "wifi", icon: "wifi-high", label: "Wi-Fi", detail, on: n.wifi_enabled, action: send(Command::SetWifi(!n.wifi_enabled)) });
        // A VPN tile when there's one saved: the one up goes down, else the first comes up
        if let Some(first) = n.vpns.first() {
            let up = n.vpns.iter().find(|v| v.active || v.connecting);
            let detail = match up {
                Some(v) if v.connecting => trf("{}, connecting…", &[&v.name]),
                Some(v) => v.name.clone(),
                None if n.vpns.len() == 1 => trf("Off · {}", &[&first.name]),
                None => "Off".into(),
            };
            let action = match up {
                Some(v) => send(Command::SetVpn(v.path.clone(), false)),
                None => send(Command::SetVpn(first.path.clone(), true)),
            };
            list.push(Tile { key: "vpn", icon: "lock", label: "VPN", detail, on: up.is_some(), action });
        }
    }
    let b = &model.bluetooth;
    if b.available {
        let connected: Vec<_> = b.connected().map(|d| d.name.clone()).collect();
        let detail = if !b.powered { "Off".to_string() } else if connected.is_empty() { "On".into() } else { connected.join(", ") };
        list.push(Tile { key: "bluetooth", icon: "bluetooth", label: "Bluetooth", detail, on: b.powered, action: send(Command::SetBluetoothPower(!b.powered)) });
    }
    let quiet = model.notifications.quiet;
    list.push(Tile { key: "dnd", icon: if quiet { "bell-slash" } else { "bell" }, label: "Do not disturb", detail: if quiet { "On".into() } else { "Off".into() }, on: quiet, action: send(Command::NotificationsQuiet) });
    list.push(Tile { key: "awake", icon: "coffee", label: "Stay awake", detail: if model.awake { "On".into() } else { "Off".into() }, on: model.awake, action: send(Command::ToggleAwake) });
    let audio = &model.audio;
    if audio.has_mic {
        list.push(Tile {
            key: "mic",
            icon: if audio.mic_muted { "microphone-off" } else { "microphone" },
            label: "Microphone",
            detail: if audio.mic_muted { "Muted".into() } else { "On".into() },
            on: !audio.mic_muted,
            action: send(Command::ToggleMicMute),
        });
    }
    let power = &model.battery;
    if !power.profiles.is_empty() {
        let at = power.profiles.iter().position(|p| *p == power.profile).unwrap_or(0);
        let next = power.profiles[(at + 1) % power.profiles.len()].clone();
        let name = match power.profile.as_str() {
            "power-saver" => "Power saver",
            "performance" => "Performance",
            _ => "Balanced",
        };
        list.push(Tile { key: "profile", icon: "energy", label: "Power", detail: name.into(), on: power.profile != "balanced", action: send(Command::SetPowerProfile(next)) });
    }
    let night = &model.night;
    if night.available {
        list.push(Tile { key: "night", icon: "nightlight", label: "Night light", detail: night.detail.clone(), on: night.on, action: Some(Action::ToggleNightLight) });
    }
    // The wallpaper changer, named after the picture up now
    let image = col.ctx.config.wallpaper.image.trim();
    let detail = if image.is_empty() { "Choose a picture".to_string() } else { crate::wallpapers::name(std::path::Path::new(image)) };
    list.push(Tile { key: "wallpaper", icon: "image", label: "Wallpaper", detail, on: false, action: Some(Action::ToggleWallpapers) });
    list.push(Tile { key: "settings", icon: "gear-six", label: "Settings", detail: "Look, lock, widgets…".into(), on: false, action: Some(Action::ToggleSettings) });
    tiles(&mut col, list);

    // Levels
    if audio.available {
        let icon = if audio.muted { "speaker-x" } else { "speaker-high" };
        let label = format!("{}%", (audio.volume * 100.0).round());
        col.slider("control.volume", Some((icon, send(Command::ToggleMute))), audio.volume, 1.0, Slider::Volume, &label);
    }
    if model.brightness.available {
        let label = format!("{}%", (model.brightness.value * 100.0).round());
        col.slider("control.brightness", Some(("brightness", None)), model.brightness.value, 1.0, Slider::Brightness, &label);
    }
    col.gap(8.0);
    now_playing(&mut col);

    // The session, at the bottom: measured now, placed once the rest is known
    let session_h = 44.0;
    let armed = col.ctx.state.armed.clone();
    let commands = col.ctx.config.commands.clone();

    // Notifications, grouped by app, as many as fit
    let notifications = &model.notifications;
    if notifications.own && !notifications.list.is_empty() {
        col.separator();
        let font = Font::new(t.text + 1.0).weight(500);
        let (_, th) = col.ctx.text.measure("Ag", font);
        let mut head = Piece::new("control.notifications", col.w, th);
        head.prims.push(Prim::Text { x: 0.0, y: 0.0, text: tr("Notifications").into(), font, color: t.color_text });
        col.push(head, th + 4.0);
        // As wide as its words, so the keyboard's ring fits them
        let (cw, _) = col.ctx.text.measure(tr("Clear all"), small);
        let mut clear = Piece::new("control.clear", cw, th);
        clear.prims.push(Prim::Text { x: 0.0, y: 3.0, text: tr("Clear all").into(), font: small, color: t.color_soft });
        clear.x = PAD + col.w - cw;
        clear.y = col.y - th - 4.0;
        clear.lift = true;
        clear.actions.left = send(Command::NotificationsClear);
        col.pieces.push(clear);
        // Apps in the order of their latest notification
        let mut apps: Vec<&str> = Vec::new();
        for n in &notifications.list {
            if !apps.contains(&n.app.as_str()) {
                apps.push(&n.app);
            }
        }
        let limit = room - session_h - SESSION_GAP - PAD - 12.0;
        let mut hidden = 0;
        for app in apps {
            let mut first = true;
            for n in notifications.list.iter().filter(|n| n.app == app) {
                // The app's name goes over its first entry, and only if that entry fits too
                let (before, y) = (col.pieces.len(), col.y);
                if first {
                    col.label(if app.is_empty() { "Other" } else { app });
                }
                // Under its app's name, the entry doesn't need to say it again
                let quiet = crate::model::Notification { app: String::new(), ..n.clone() };
                let (pieces, h) = crate::cards::entry(t, col.ctx.text, &quiet, PAD, col.y, col.w);
                if col.y + h > limit {
                    col.pieces.truncate(before);
                    col.y = y;
                    hidden += 1;
                    continue;
                }
                first = false;
                col.pieces.extend(pieces);
                col.y += h;
            }
        }
        if hidden > 0 {
            col.note(&trf("{} more in the notification centre", &[&hidden]));
        }
    }

    // Lock, sleep, log out, restart, shut down; the drastic ones ask twice
    col.separator();
    col.gap(SESSION_GAP);
    let entries: [(&str, &str, Command, bool); 5] = [
        ("lock", "lock", Command::Run(commands.lock.clone()), false),
        ("suspend", "sleep", Command::Run(commands.suspend.clone()), false),
        ("logout", "logout", if commands.logout.is_empty() { Command::Quit } else { Command::Run(commands.logout.clone()) }, true),
        ("reboot", "restart", Command::Run(commands.reboot.clone()), true),
        ("poweroff", "power", Command::Run(commands.poweroff.clone()), true),
    ];
    let slot = col.w / entries.len() as f32;
    for (i, (key, icon, command, drastic)) in entries.into_iter().enumerate() {
        let is_armed = armed.as_deref() == Some(key);
        let mut button = Piece::new(format!("control.session.{key}"), 40.0, 40.0);
        // A hairline ring like a tile that's off, nothing inside (so it sits in the card, frosted
        // or not, and the hover's layer shows through); asking twice, filled
        if is_armed {
            button.prims.push(Prim::Rect { x: 0.0, y: 0.0, w: 40.0, h: 40.0, radius: 20.0, color: t.error_container });
        } else {
            button.prims.push(crate::widgets::outline(0.5, 0.5, 39.0, 39.0, 19.5, 1.0, t.hairline()));
        }
        button.prims.push(Prim::Icon { x: 10.0, y: 10.0, size: 20.0, name: icon.into(), color: if is_armed { t.warn } else { t.color_text } });
        button.label = Some(if is_armed { "Click again".into() } else { key.into() });
        button.actions.left = Some(if drastic && !is_armed { Action::Arm(key.into()) } else { close_after(command) });
        button.highlight = true;
        button.pad = 8.0;
        button.x = PAD + slot * i as f32 + (slot - 40.0) / 2.0;
        button.y = col.y;
        col.pieces.push(button);
    }
    col.gap(session_h);

    let h = (col.y + PAD - 6.0).round();
    let mut pieces = Vec::with_capacity(col.pieces.len() + 1);
    // Hung from the right edge of the frame, from the bar down to the bottom edge
    pieces.push(card(t, w, h, 1 | 2 | 4));
    pieces.extend(col.pieces);
    Built { w, h, pieces }
}
