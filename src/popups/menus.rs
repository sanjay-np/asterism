//! The menus that open from the bar, one function each: calendar, music, sound, network,
//! bluetooth, battery, session, machine, traffic, notifications, timers, weather, capture,
//! keyboard, privacy and the tray apps' own.

use super::*;
use crate::i18n::Lang;
use crate::model::PhoneAsk;

pub(super) fn calendar(col: &mut Col) {
    let t = col.theme();
    let today = col.ctx.now.date_naive();
    let first_this = today.with_day(1).expect("first");
    let months = first_this.year() * 12 + first_this.month0() as i32 + col.ctx.state.month;
    let first = NaiveDate::from_ymd_opt(months.div_euclid(12), months.rem_euclid(12) as u32 + 1, 1).expect("month");
    let age = moon_age(today);
    let subtitle = if col.ctx.state.month == 0 { moon_name(age).to_string() } else { tr("Scroll or click the title to come back").into() };

    // The month as a title, the moon beside it, arrows to move
    let title_top = col.y;
    col.title("cal.title", &crate::i18n::day(first, "%B %Y"), &subtitle);
    if let Some(title) = col.pieces.last_mut() {
        title.actions.left = Some(Action::Month(0));
        title.actions.up = Some(Action::Month(-1));
        title.actions.down = Some(Action::Month(1));
    }
    let r = 9.0;
    let mut moon = Piece::new("cal.moon", r * 2.0, r * 2.0);
    let k = age / 29.530_588_853;
    let lit = (1.0 - (std::f64::consts::TAU * k).cos()) / 2.0;
    // Its lit side is the words' colour, but a dark moon reads as a new one: grey in the light scheme
    let shine = if t.light { t.outline.alpha(0.6) } else { t.color_text.alpha(0.92) };
    moon.prims.push(Prim::Rect { x: 0.0, y: 0.0, w: r * 2.0, h: r * 2.0, radius: r, color: shine });
    let dx = if k < 0.5 { -2.0 * r * lit as f32 } else { 2.0 * r * lit as f32 };
    moon.prims.push(Prim::Rect { x: dx, y: 0.0, w: r * 2.0, h: r * 2.0, radius: r, color: t.card_deep.alpha(0.94) });
    moon.label = Some(tr(moon_name(age)).into());
    moon.x = PAD + col.w - 70.0;
    moon.y = title_top + 4.0;
    col.pieces.push(moon);
    for (i, (icon, step)) in [("caret-left", -1), ("caret-right", 1)].into_iter().enumerate() {
        let mut arrow = Piece::new(format!("cal.{icon}"), 20.0, 24.0);
        arrow.prims.push(Prim::Icon { x: 1.0, y: 3.0, size: 18.0, name: icon.into(), color: t.color_soft });
        arrow.actions.left = Some(Action::Month(col.ctx.state.month + step));
        arrow.lift = true;
        arrow.x = PAD + col.w - 42.0 + i as f32 * 22.0;
        arrow.y = title_top + 1.0;
        col.pieces.push(arrow);
    }

    let cell = col.w / 7.0;
    let small = Font::new(t.text - 3.0);
    let mut header = Piece::new("cal.days", col.w, 18.0);
    // Weeks start on Sunday in English, on Monday in French
    let monday = crate::i18n::lang() == Lang::French;
    let names = if monday { ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"] } else { ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"] };
    for (i, day) in names.iter().map(|d| tr(d)).enumerate() {
        let (dw, _) = col.ctx.text.measure(day, small);
        header.prims.push(Prim::Text { x: i as f32 * cell + (cell - dw) / 2.0, y: 0.0, text: (*day).into(), font: small, color: t.color_soft.fade(0.8) });
    }
    col.push(header, 22.0);

    let start = first - Duration::days(if monday { first.weekday().num_days_from_monday() } else { first.weekday().num_days_from_sunday() } as i64);
    let font = Font::new(t.text).tnum();
    let row_h = 30.0;
    let mut grid = Piece::new("cal.grid", col.w, row_h * 6.0);
    grid.pad = 16.0;
    for i in 0..42 {
        let day = start + Duration::days(i);
        let (cx, cy) = ((i % 7) as f32 * cell + cell / 2.0, (i / 7) as f32 * row_h + row_h / 2.0);
        let label = day.day().to_string();
        let (dw, dh) = col.ctx.text.measure(&label, font);
        let here = day.month() == first.month();
        let color = if day == today {
            // Today: a filled circle
            grid.prims.push(Prim::Rect { x: cx - 14.0, y: cy - 14.0, w: 28.0, h: 28.0, radius: 14.0, color: t.primary });
            t.on_primary
        } else if here {
            t.color_text
        } else {
            t.color_soft.alpha(0.3)
        };
        let font = if day == today { font.weight(600) } else { font };
        grid.prims.push(Prim::Text { x: cx - dw / 2.0, y: cy - dh / 2.0, text: label, font, color });
    }
    grid.actions.up = Some(Action::Month(col.ctx.state.month - 1));
    grid.actions.down = Some(Action::Month(col.ctx.state.month + 1));
    col.push(grid, row_h * 6.0 + 4.0);
}

pub(super) fn media(col: &mut Col) {
    let t = col.theme();
    let model = col.ctx.model;
    let Some(player) = model.media.player() else {
        col.empty("media.none", "music", "Nothing playing", "Music or a video from any app shows up here, with its controls.");
        // A way to start some: the music and video players you have (the desktop files are
        // read when the dock first comes up; asked for here when it hasn't)
        if model.apps.is_empty() && !col.ctx.requested.contains("apps") {
            col.ctx.requests.push(Command::LoadApps);
        }
        let players: Vec<(String, String)> = model
            .apps
            .iter()
            .filter(|e| {
                let about = format!("{} {} {}", e.name, e.generic, e.keywords).to_lowercase();
                ["music", "audio player", "media player", "video player", "podcast"].iter().any(|w| about.contains(w))
            })
            .take(3)
            .map(|e| (e.id.clone(), e.name.clone()))
            .collect();
        if !players.is_empty() {
            col.separator();
            col.gap(2.0);
            for (n, (id, name)) in players.into_iter().enumerate() {
                let action = Action::Both(Box::new(Action::DockLaunch(id.clone())), Box::new(Action::CloseMenu));
                col.row(&format!("media.open.{n}"), Some("play"), &trf("Open {}", &[&name]), "", Mark::None, true, Some(action));
            }
        }
        return;
    };
    let art = 76.0;
    let mut header = Piece::new("media.header", col.w, art);
    if let Some(image) = model.art.get(&player.art_url) {
        header.prims.push(Prim::Image { x: 0.0, y: 0.0, w: art, h: art, image: image.clone(), tint: None, radius: t.round(12.0) });
    } else {
        if !player.art_url.is_empty() && !col.ctx.requested.contains(&player.art_url) {
            col.ctx.requests.push(Command::FetchArt(player.art_url.clone()));
        }
        header.prims.push(Prim::Rect { x: 0.0, y: 0.0, w: art, h: art, radius: t.round(12.0), color: t.container_highest });
        header.prims.push(Prim::Icon { x: art / 2.0 - 14.0, y: art / 2.0 - 14.0, size: 28.0, name: "music".into(), color: t.color_soft });
    }
    let x = art + 14.0;
    let room = col.w - x;
    let big = Font::new(t.text + 3.0).weight(500);
    let small = Font::new(t.text - 1.0);
    let title = crate::bar::Ctx::ellipsize_with(col.ctx.text, &player.title, big, room);
    let artist = crate::bar::Ctx::ellipsize_with(col.ctx.text, &player.artist, small, room);
    let album = crate::bar::Ctx::ellipsize_with(col.ctx.text, &player.album, small, room);
    let (_, bh) = col.ctx.text.measure("Ag", big);
    let (_, sh) = col.ctx.text.measure("Ag", small);
    let top = (art - bh - sh * 2.0) / 2.0;
    header.prims.push(Prim::Text { x, y: top, text: title, font: big, color: t.color_text });
    header.prims.push(Prim::Text { x, y: top + bh, text: artist, font: small, color: t.color_soft });
    header.prims.push(Prim::Text { x, y: top + bh + sh, text: album, font: small, color: t.color_soft.fade(0.7) });
    col.push(header, art + 10.0);

    if player.length > 0 {
        let position = player.position_now();
        let label = format!("{} / {}", clock_time(position), clock_time(player.length));
        col.slider("media.seek", None, position as f32, player.length as f32, Slider::Seek, &label);
    }

    // Back, play or pause, forward, in the middle
    let controls: [(&str, Option<Action>, f32); 3] = [
        ("skip-back", player.can_previous.then(|| Action::Send(Command::MediaPrevious(player.bus.clone()))), 22.0),
        (if player.playing { "pause" } else { "play" }, Some(Action::Send(Command::MediaPlayPause(player.bus.clone()))), 30.0),
        ("skip-forward", player.can_next.then(|| Action::Send(Command::MediaNext(player.bus.clone()))), 22.0),
    ];
    let row_h = 44.0;
    let total: f32 = controls.iter().map(|c| c.2).sum::<f32>() + 36.0 * 2.0;
    let mut x = (col.w - total) / 2.0;
    for (icon, action, size) in controls {
        let mut button = Piece::new(format!("media.{icon}"), size, size);
        let dim = if action.is_some() { 1.0 } else { 0.35 };
        let primary = size > 24.0;
        if primary {
            button.prims.push(Prim::Rect { x: -6.0, y: -6.0, w: size + 12.0, h: size + 12.0, radius: (size + 12.0) / 2.0, color: t.primary });
        }
        let inner = size * 0.75;
        button.prims.push(Prim::Icon { x: (size - inner) / 2.0, y: (size - inner) / 2.0, size: inner, name: icon.into(), color: if primary { t.on_primary } else { t.color_text.fade(dim) } });
        button.actions.left = action;
        button.lift = true;
        button.pad = 8.0;
        button.x = PAD + x;
        button.y = col.y + (row_h - size) / 2.0;
        col.pieces.push(button);
        x += size + 36.0;
    }
    col.gap(row_h + 4.0);

    if model.media.players.len() > 1 {
        col.separator();
        for (i, other) in model.media.players.iter().enumerate() {
            let mark = Mark::Radio(Some(i) == model.media.current);
            let value = if other.playing { "playing" } else { "" };
            col.row(&format!("media.player.{i}"), Some("music"), &other.identity, value, mark, true, send(Command::MediaChoose(other.bus.clone())));
        }
    }
}

pub(super) fn sound(col: &mut Col) {
    let model = col.ctx.model;
    let audio = &model.audio;
    if !audio.available {
        col.title("sound.title", "Sound", "No sound server found");
        return;
    }
    let sink = audio.sinks.iter().find(|s| s.name == audio.sink).map(|s| s.description.clone()).unwrap_or_default();
    col.title("sound.title", "Sound", &sink);
    let icon = if audio.muted { "speaker-x" } else { "speaker-high" };
    let label = format!("{}%", (audio.volume * 100.0).round());
    col.slider("sound.volume", Some((icon, send(Command::ToggleMute))), audio.volume, 1.0, Slider::Volume, &label);
    let brightness = &model.brightness;
    if brightness.available {
        let label = format!("{}%", (brightness.value * 100.0).round());
        col.slider("sound.brightness", Some(("brightness", None)), brightness.value, 1.0, Slider::Brightness, &label);
    }
    if audio.has_mic {
        col.row("sound.mic", Some(if audio.mic_muted { "microphone-off" } else { "microphone" }), "Microphone", "", Mark::Switch(!audio.mic_muted), true, send(Command::ToggleMicMute));
    }
    if audio.sinks.len() > 1 {
        col.separator();
        for (i, device) in audio.sinks.iter().enumerate() {
            col.row(&format!("sound.sink.{i}"), None, &device.description, "", Mark::Radio(device.name == audio.sink), true, send(Command::SetDefaultSink(device.name.clone())));
        }
    }
    if !audio.streams.is_empty() {
        col.separator();
        for stream in &audio.streams {
            col.note(&stream.app);
            let label = format!("{}%", (stream.volume * 100.0).round());
            col.slider(&format!("sound.stream.{}", stream.index), None, stream.volume, 1.0, Slider::Stream(stream.index), &label);
        }
    }
}

pub(super) fn network(col: &mut Col) {
    let n = &col.ctx.model.network;
    if !n.available {
        col.title("net.title", "Network", "NetworkManager isn't running");
        return;
    }
    if !col.ctx.requested.contains("scan") {
        col.ctx.requests.push(Command::ScanWifi);
    }
    let subtitle = match n.kind.as_str() {
        "" => "Offline".to_string(),
        _ if n.address.is_empty() => n.name.clone(),
        _ => format!("{} · {}", n.name, n.address),
    };
    col.title("net.title", "Network", &subtitle);
    col.row("net.wifi", Some("wifi-high"), "Wi-Fi", "", Mark::Switch(n.wifi_enabled), true, send(Command::SetWifi(!n.wifi_enabled)));
    if n.wifi_enabled {
        if n.access_points.is_empty() {
            col.note("Looking for networks…");
        }
        for (i, ap) in n.access_points.iter().enumerate() {
            let icon = if ap.strength > 66 { "wifi-high" } else if ap.strength > 33 { "wifi-medium" } else { "wifi-low" };
            let value = if ap.active {
                "connected"
            } else if ap.known {
                "saved"
            } else if ap.enterprise {
                "802.1X"
            } else if ap.secure {
                "secured"
            } else {
                ""
            };
            // Saved and open ones join at once; a new secured one asks for its password
            let action = if ap.active {
                None
            } else if ap.secure && !ap.known {
                Some(Action::WifiAsk(ap.ssid.clone()))
            } else {
                Some(Action::Both(Box::new(Action::Send(Command::ConnectWifi(ap.ssid.clone()))), Box::new(Action::CloseMenu)))
            };
            col.row(&format!("net.ap.{i}"), Some(icon), &ap.ssid, value, Mark::None, true, action);
        }
    }
    // The saved VPNs, each with its switch
    if !n.vpns.is_empty() {
        col.separator();
        col.label("VPN");
        for (i, vpn) in n.vpns.iter().enumerate() {
            let value = if vpn.connecting { "connecting…" } else { "" };
            col.row(&format!("net.vpn.{i}"), Some("lock"), &vpn.name, value, Mark::Switch(vpn.active || vpn.connecting), true, send(Command::SetVpn(vpn.path.clone(), !(vpn.active || vpn.connecting))));
        }
    }
    if !col.ctx.config.commands.network.is_empty() {
        col.separator();
        let command = col.ctx.config.commands.network.clone();
        col.row("net.settings", Some("gear-six"), "Network settings", "", Mark::None, true, Some(close_after(Command::Run(command))));
    }
}

pub(super) fn bluetooth(col: &mut Col) {
    let b = &col.ctx.model.bluetooth;
    if !b.available {
        col.title("bt.title", "Bluetooth", "No adapter found");
        return;
    }
    let connected = b.connected().count();
    let subtitle = if !b.powered { "Off".to_string() } else if connected == 0 { "Nothing connected".into() } else { trf("{} connected", &[&connected]) };
    col.title("bt.title", "Bluetooth", &subtitle);
    col.row("bt.power", Some("bluetooth"), "Bluetooth", "", Mark::Switch(b.powered), true, send(Command::SetBluetoothPower(!b.powered)));
    // Opening the menu looks around for a while
    if b.powered && !col.ctx.requested.contains("btscan") {
        col.ctx.requests.push(Command::ScanBluetooth);
    }
    if b.powered && !b.devices.is_empty() {
        col.separator();
        let armed = col.ctx.state.armed.clone();
        for (i, device) in b.devices.iter().enumerate() {
            let key = format!("bt.dev.{i}");
            let forgetting = armed.as_deref() == Some(key.as_str());
            let value = match (forgetting, device.connected, device.battery) {
                (true, ..) => "right-click again".to_string(),
                (_, true, level) if level >= 0 => format!("{level}%"),
                (_, true, _) => "connected".into(),
                _ => String::new(),
            };
            let label = if forgetting { trf("Forget {}?", &[&device.name]) } else { device.name.clone() };
            let icon = if device.connected { "bluetooth-connected" } else { "bluetooth" };
            col.row(&key, Some(icon), &label, &value, Mark::None, true, send(Command::BluetoothConnect(device.path.clone(), !device.connected)));
            // A right-click forgets it, after a second one
            if let Some(row) = col.pieces.iter_mut().rev().find(|p| p.key == key) {
                row.actions.right = Some(if forgetting { close_after(Command::BluetoothForget(device.path.clone())) } else { Action::Arm(key.clone()) });
            }
        }
    }
    if b.powered {
        col.separator();
        col.gap(4.0);
        col.label("Nearby");
        if b.nearby.is_empty() {
            col.note(if b.discovering { "Looking for devices…" } else { "Nothing new nearby" });
        }
        for (i, device) in b.nearby.iter().enumerate() {
            col.row(&format!("bt.near.{i}"), Some("bluetooth"), &device.name, "pair", Mark::None, true, Some(close_after(Command::BluetoothPair(device.path.clone()))));
        }
    }
    if !col.ctx.config.commands.bluetooth.is_empty() {
        col.separator();
        let command = col.ctx.config.commands.bluetooth.clone();
        col.row("bt.settings", Some("gear-six"), "Bluetooth settings", "", Mark::None, true, Some(close_after(Command::Run(command))));
    }
}

pub(super) fn power(col: &mut Col) {
    let t = col.theme();
    let b = &col.ctx.model.battery;
    col.title("power.title", "Battery", &battery_line(b));
    // The level as a thick progress bar
    let mut level = Piece::new("power.level", col.w, 18.0);
    let fill = b.level.clamp(0.0, 1.0);
    let color = if b.on_battery && b.level < 0.15 { t.warn } else { t.primary };
    level.prims.push(Prim::Rect { x: 0.0, y: 4.0, w: col.w, h: 10.0, radius: 5.0, color: t.secondary_container });
    level.prims.push(Prim::Rect { x: 0.0, y: 4.0, w: (col.w * fill).max(10.0), h: 10.0, radius: 5.0, color });
    level.pad = 16.0;
    col.push(level, 26.0);
    if !b.profiles.is_empty() {
        col.separator();
        for (i, profile) in b.profiles.iter().enumerate() {
            let (icon, label) = match profile.as_str() {
                "power-saver" => ("sleep", "Power saver"),
                "balanced" => ("energy", "Balanced"),
                "performance" => ("speed", "Performance"),
                other => ("energy", other),
            };
            col.row(&format!("power.profile.{i}"), Some(icon), label, "", Mark::Radio(*profile == b.profile), true, send(Command::SetPowerProfile(profile.clone())));
        }
    }
}

pub(super) fn session(col: &mut Col) {
    let commands = &col.ctx.config.commands;
    let armed = col.ctx.state.armed.clone();
    let entries: [(&str, &str, &str, Command, bool); 5] = [
        ("lock", "lock", "Lock", Command::Run(commands.lock.clone()), false),
        ("suspend", "sleep", "Sleep", Command::Run(commands.suspend.clone()), false),
        ("logout", "logout", "Log out", if commands.logout.is_empty() { Command::Quit } else { Command::Run(commands.logout.clone()) }, true),
        ("reboot", "restart", "Restart", Command::Run(commands.reboot.clone()), true),
        ("poweroff", "power", "Shut down", Command::Run(commands.poweroff.clone()), true),
    ];
    for (key, icon, label, command, drastic) in entries {
        // Drastic ones ask for a second click
        let is_armed = armed.as_deref() == Some(key);
        let action = if drastic && !is_armed { Action::Arm(key.into()) } else { close_after(command) };
        let label = if is_armed { trf("{}? Click again", &[&tr(label)]) } else { label.to_string() };
        col.row(&format!("session.{key}"), Some(icon), &label, "", Mark::None, true, Some(action));
    }
}

pub(super) fn machine(col: &mut Col) {
    let t = col.theme();
    let m = &col.ctx.model.machine;
    let subtitle = if m.temperature > 0.0 { trf("{} cores · {}°C", &[&m.cores.len(), &m.temperature.round()]) } else { trf("{} cores", &[&m.cores.len()]) };
    col.title("machine.title", "Machine", &subtitle);
    // A bar per core, as tall as it works
    let per_row = 16usize;
    let rows = m.cores.len().div_ceil(per_row).max(1);
    let gap = col.w / per_row as f32;
    let row_h = 44.0;
    let mut stars = Piece::new("machine.cores", col.w, rows as f32 * row_h);
    for (i, load) in m.cores.iter().enumerate() {
        let (x, top) = ((i % per_row) as f32 * gap + gap * 0.2, (i / per_row) as f32 * row_h + 4.0);
        let (w, h) = (gap * 0.6, row_h - 10.0);
        stars.prims.push(Prim::Rect { x, y: top, w, h, radius: w / 2.0, color: t.secondary_container });
        let filled = (h * load.clamp(0.0, 1.0)).max(w);
        stars.prims.push(Prim::Rect { x, y: top + h - filled, w, h: filled, radius: w / 2.0, color: if *load > 0.85 { t.warn } else { t.primary } });
    }
    let h = stars.h;
    col.push(stars, h + 8.0);
    col.row("machine.cpu", Some("cpu"), "Processor", &format!("{}%", (m.cpu * 100.0).round()), Mark::None, true, None);
    let memory = trf("{} / {} GB", &[&format!("{:.1}", m.memory_used_kib as f64 / 1_048_576.0), &format!("{:.1}", m.memory_total_kib as f64 / 1_048_576.0)]);
    col.row("machine.memory", Some("ram"), "Memory", &memory, Mark::None, true, None);
    if !col.ctx.config.commands.monitor.is_empty() {
        col.separator();
        let command = col.ctx.config.commands.monitor.clone();
        col.row("machine.open", Some("apps"), "System monitor", "", Mark::None, true, Some(close_after(Command::Run(command))));
    }
}

pub(super) fn traffic(col: &mut Col) {
    let m = &col.ctx.model.machine;
    col.title("traffic.title", "Traffic", "Every interface but the loopback");
    col.row("traffic.down", Some("down"), "Download", &rate(m.download), Mark::None, true, None);
    col.row("traffic.up", Some("up"), "Upload", &rate(m.upload), Mark::None, true, None);
    let size = |bytes: u64| if bytes >= 1 << 30 { trf("{} GB", &[&format!("{:.2}", bytes as f64 / (1u64 << 30) as f64)]) } else { trf("{} MB", &[&format!("{:.1}", bytes as f64 / (1u64 << 20) as f64)]) };
    col.separator();
    col.note("Since the bar started");
    col.row("traffic.total.down", Some("down"), "Received", &size(m.downloaded), Mark::None, true, None);
    col.row("traffic.total.up", Some("up"), "Sent", &size(m.uploaded), Mark::None, true, None);
}

pub(super) fn notifications(col: &mut Col) {
    let n = &col.ctx.model.notifications;
    let subtitle = match n.list.len() {
        0 => "Nothing new".to_string(),
        1 => "One notification".into(),
        count => trf("{} notifications", &[&count]),
    };
    col.title("centre.title", "Notifications", &subtitle);
    col.row("centre.quiet", Some(if n.quiet { "bell-slash" } else { "bell" }), "Do not disturb", "", Mark::Switch(n.quiet), true, send(Command::NotificationsQuiet));
    if n.list.is_empty() {
        col.separator();
        col.empty("centre.none", "bell", "You're all caught up", if n.quiet { "Do not disturb is on: new ones wait here quietly." } else { "New notifications show up here." });
        return;
    }
    col.row("centre.clear", Some("close"), "Clear all", "", Mark::None, true, send(Command::NotificationsClear));
    col.separator();
    let list = n.list.clone();
    for notification in &list {
        let (pieces, h) = crate::cards::entry(col.ctx.theme, col.ctx.text, notification, PAD, col.y, col.w);
        col.pieces.extend(pieces);
        col.y += h;
    }
}

pub(super) fn timer(col: &mut Col) {
    use crate::model::TimerAction as T;
    use crate::timers::{Phase, clock_text, length_text};
    let t = col.theme();
    let timers = &col.ctx.model.timers;
    let now = std::time::Instant::now();
    let act = |a: T| Some(Action::Timer(a));

    col.label("Countdown");
    match timers.countdown {
        Some(c) => {
            let left = c.clock.left(now);
            let about = if c.clock.running() { trf("of {}", &[&length_text(c.total)]) } else { "paused".to_string() };
            col.big_time("timer.countdown", &clock_text(left), &about, Some(1.0 - left.as_secs_f32() / c.total.as_secs_f32().max(1.0)), t.primary);
            col.buttons(
                "timer.countdown.do",
                vec![
                    ("+1 min".into(), false, act(T::CountdownAdd(60))),
                    (if c.clock.running() { "Pause" } else { "Go on" }.into(), true, act(T::CountdownPause)),
                    ("Cancel".into(), false, act(T::CountdownCancel)),
                ],
            );
        }
        None => {
            let chip = |m: u64| (length_text(crate::timers::mins(m)), false, act(T::Countdown(m * 60)));
            col.buttons("timer.presets.a", vec![chip(1), chip(5), chip(10), chip(15)]);
            col.buttons("timer.presets.b", vec![chip(25), chip(45), chip(60), chip(120)]);
        }
    }
    col.separator();
    col.gap(4.0);

    col.label("Focus");
    let s = timers.settings;
    match timers.focus {
        Some(f) => {
            let left = f.clock.left(now);
            let about = match (f.phase, f.clock.running()) {
                (_, false) => "paused".to_string(),
                (Phase::Work, _) => trf("focus · round {} of {}", &[&((f.round - 1) % s.rounds.max(1) + 1), &s.rounds]),
                (Phase::ShortBreak, _) => "short break".into(),
                (Phase::LongBreak, _) => "long break".into(),
            };
            let color = if f.phase == Phase::Work { t.primary } else { t.palette.tertiary };
            col.big_time("timer.focus", &clock_text(left), &about, Some(1.0 - left.as_secs_f32() / f.total.as_secs_f32().max(1.0)), color);
            let skip = if f.phase == Phase::Work { "Break now" } else { "Skip break" };
            col.buttons(
                "timer.focus.do",
                vec![(if f.clock.running() { "Pause" } else { "Go on" }.into(), true, act(T::FocusPause)), (skip.into(), false, act(T::FocusSkip)), ("Stop".into(), false, act(T::Focus))],
            );
        }
        None => {
            col.note(&trf("{} focus · {} break · {} every {}th", &[&length_text(s.work), &length_text(s.short_break), &length_text(s.long_break), &s.rounds]));
            col.gap(4.0);
            col.buttons("timer.focus.start", vec![(trf("Start {}", &[&length_text(s.work)]), true, act(T::Focus))]);
        }
    }
    col.separator();
    col.gap(4.0);

    col.label("Stopwatch");
    let watch = &timers.stopwatch;
    let elapsed = watch.elapsed(now);
    let running = watch.since.is_some();
    let about = if running { "running" } else if elapsed.is_zero() { "" } else { "stopped" };
    col.big_time("timer.watch", &clock_text(elapsed), about, None, t.primary);
    col.gap(6.0);
    let main = if running { "Stop" } else if elapsed.is_zero() { "Start" } else { "Go on" };
    col.buttons(
        "timer.watch.do",
        vec![(main.into(), true, act(T::Stopwatch)), ("Lap".into(), false, if running { act(T::StopwatchLap) } else { None }), ("Reset".into(), false, act(T::StopwatchReset))],
    );
    // The newest laps, each with its own length
    let laps = &watch.laps;
    for (n, at) in laps.iter().enumerate().rev().take(5) {
        let before = if n > 0 { laps[n - 1] } else { std::time::Duration::ZERO };
        col.row(&format!("timer.lap.{n}"), None, &trf("Lap {}", &[&(n + 1)]), &format!("{}   +{}", clock_text(*at), clock_text(*at - before)), Mark::None, true, None);
    }
}

pub(super) fn weather(col: &mut Col) {
    use crate::weather::{describe, icon};
    let t = col.theme();
    let w = &col.ctx.model.weather;
    if !w.available {
        col.title("weather.title", "Weather", "Not here yet: no connection, or the place wasn't found");
        col.buttons("weather.refresh", vec![("Try again".into(), true, Some(Action::Send(Command::WeatherRefresh)))]);
        return;
    }
    col.title("weather.title", if w.place.is_empty() { "Weather" } else { &w.place }, &trf("{}, feels like {}°", &[&describe(w.code), &format!("{:.0}", w.feels_like)]));
    // Now, big
    let font = Font::new(t.text + 23.0).weight(500).tnum();
    let now = format!("{:.0}{}", w.temperature, w.temperature_unit);
    let (tw, th) = col.ctx.text.measure(&now, font);
    let mut big = Piece::new("weather.now", col.w, th);
    big.prims.push(Prim::Icon { x: 0.0, y: (th - 40.0) / 2.0, size: 40.0, name: icon(w.code, w.is_day).into(), color: t.primary });
    big.prims.push(Prim::Text { x: 52.0, y: 0.0, text: now, font, color: t.color_text });
    let _ = tw;
    col.push(big, th + 8.0);
    col.row("weather.humidity", Some("drizzle"), "Humidity", &format!("{:.0}%", w.humidity), Mark::None, true, None);
    col.row("weather.wind", Some("speed"), "Wind", &format!("{:.0} {}", w.wind, w.wind_unit), Mark::None, true, None);
    if !w.sunrise.is_empty() {
        col.row("weather.sun", Some("sun"), "Sunrise · sunset", &format!("{} · {}", w.sunrise, w.sunset), Mark::None, true, None);
    }
    if !w.days.is_empty() {
        col.separator();
        col.gap(4.0);
        col.label("Next days");
        let today = col.ctx.now.date_naive();
        for day in &w.days {
            let name = match (day.date - today).num_days() {
                0 => "Today".to_string(),
                1 => "Tomorrow".to_string(),
                _ => crate::i18n::day(day.date, "%A"),
            };
            let rain = if day.rain >= 20 { format!("   {}", trf("{}% rain", &[&day.rain])) } else { String::new() };
            col.row(&format!("weather.day.{}", day.date), Some(icon(day.code, true)), &name, &format!("{:.0}° / {:.0}°{rain}", day.max, day.min), Mark::None, true, None);
        }
    }
    col.gap(6.0);
    col.buttons("weather.refresh", vec![("Refresh".into(), false, Some(Action::Send(Command::WeatherRefresh)))]);
}

pub(super) fn capture(col: &mut Col) {
    use crate::model::Capture;
    col.label("Screenshot");
    col.row("capture.region", Some("capture"), "A region you choose", "", Mark::None, true, Some(close_after(Command::Screenshot(Capture::Region))));
    col.row("capture.screen", Some("image"), "The whole screen", "", Mark::None, true, Some(close_after(Command::Screenshot(Capture::Screen))));
    if crate::services::detect_compositor() == crate::model::CompositorKind::Niri {
        col.row("capture.window", Some("layout"), "The window in focus", "", Mark::None, true, Some(close_after(Command::Screenshot(Capture::Window))));
    }
    // Text off the screen: what's in a region, onto the clipboard
    if crate::services::capture::TEXT_TOOLS.iter().all(|t| crate::config::command_available(t)) {
        col.row("capture.text", Some("clipboard"), "Copy text from a region", "", Mark::None, true, Some(close_after(Command::ScreenText)));
    } else {
        col.note("Copying text off the screen needs grim, slurp and tesseract.");
    }
    col.separator();
    col.gap(4.0);
    col.label("Record");
    if col.ctx.model.recording.is_some() {
        col.row("capture.stop", Some("close"), "Stop recording", "", Mark::None, true, Some(close_after(Command::RecordStop)));
    } else if crate::config::command_available("wf-recorder") {
        col.row("capture.record", Some("play"), "Record the screen", "", Mark::None, true, Some(close_after(Command::RecordStart { audio: false })));
        col.row("capture.record.audio", Some("speaker-high"), "Record with sound", "", Mark::None, true, Some(close_after(Command::RecordStart { audio: true })));
    } else {
        col.note("Recording needs wf-recorder: install it, and it shows up here.");
    }
}

pub(super) fn keyboard(col: &mut Col) {
    let c = &col.ctx.model.compositor;
    col.title("kb.title", "Keyboard", "");
    for (i, code) in c.layouts.iter().enumerate() {
        let name = c.layout_names.get(i).cloned().unwrap_or_else(|| code.to_uppercase());
        col.row(&format!("kb.{i}"), Some("keyboard"), &name, &code.to_uppercase(), Mark::Radio(i == c.layout), true, send(Command::SetLayout(i)));
    }
}

/// Who is using the microphone, a camera or the screen, with what can be done about it here:
/// muting the microphone, and stopping a screencast where the compositor allows it (niri).
/// A camera goes off when its app lets go of it; nothing outside the app can take it away.
/// The phones paired through KDE Connect: each one's battery, and what to ask of it.
pub(super) fn phone(col: &mut Col) {
    let phones = &col.ctx.model.phones;
    if phones.is_empty() {
        col.title("phone.title", "Phone", "");
        col.note("Pair a phone in KDE Connect, and it shows up here.");
        return;
    }
    let reach = phones.iter().filter(|p| p.reachable).count();
    let subtitle = if reach == 0 { tr("None in reach").to_string() } else { trf("{} in reach", &[&reach]) };
    col.title("phone.title", "Phone", &subtitle);
    for (i, phone) in phones.iter().enumerate() {
        col.label(&phone.name.to_uppercase());
        if !phone.reachable {
            col.row(&format!("phone.{i}.away"), Some("phone"), "Not in reach", "", Mark::None, false, None);
            col.gap(6.0);
            continue;
        }
        if phone.charge >= 0 {
            let icon = if phone.charging { "battery-charging" } else if phone.charge > 50 { "battery-high" } else if phone.charge > 15 { "battery-low" } else { "battery-warning" };
            let detail = if phone.charging { trf("{}% · charging", &[&phone.charge]) } else { format!("{}%", phone.charge) };
            col.row(&format!("phone.{i}.battery"), Some(icon), "Battery", &detail, Mark::None, true, None);
        }
        let ask = |what| send(Command::Phone(phone.id.clone(), what));
        col.row(&format!("phone.{i}.ring"), Some("bell"), "Ring it", "To find it", Mark::None, true, ask(PhoneAsk::Ring));
        col.row(&format!("phone.{i}.clipboard"), Some("clipboard"), "Send the clipboard", "", Mark::None, true, ask(PhoneAsk::Clipboard));
        col.row(&format!("phone.{i}.ping"), Some("phone"), "Ping", "", Mark::None, true, ask(PhoneAsk::Ping));
        col.gap(6.0);
    }
}

pub(super) fn privacy(col: &mut Col) {
    let model = col.ctx.model;
    let using = crate::privacy::InUse::of(model, &col.ctx.config.privacy);
    if using.is_empty() {
        col.title("privacy.title", "Privacy", "");
        col.note("Nothing is using your microphone, camera or screen.");
        return;
    }
    col.title("privacy.title", "In use", "Apps using your microphone, camera or screen");
    if !using.microphone.is_empty() {
        col.label("Microphone");
        for (i, app) in using.microphone.iter().enumerate() {
            col.row(&format!("privacy.mic.{i}"), Some("microphone"), app, "", Mark::None, true, None);
        }
        let muted = model.audio.mic_muted;
        col.row("privacy.mute", Some(if muted { "microphone-off" } else { "microphone" }), "Mute the microphone", "", Mark::Switch(muted), true, send(Command::ToggleMicMute));
        col.gap(8.0);
    }
    if !using.camera.is_empty() {
        col.label("Camera");
        for (i, app) in using.camera.iter().enumerate() {
            col.row(&format!("privacy.camera.{i}"), Some("camera"), app, "", Mark::None, true, None);
        }
        col.gap(8.0);
    }
    if !using.screen.is_empty() {
        col.label("Screen");
        let small = Font::new(col.theme().text - 1.0).tnum();
        for (i, cast) in using.screen.iter().enumerate() {
            let what = crate::bar::Ctx::ellipsize_with(col.ctx.text, &crate::privacy::cast_target(cast), small, (col.w * 0.45).round());
            col.row(&format!("privacy.cast.{i}"), Some("screen-share"), &crate::privacy::cast_app(cast), &what, Mark::None, true, None);
        }
        // One button for each session that can be stopped (a session may hold several streams)
        let mut sessions: Vec<(u64, String)> = Vec::new();
        for cast in &using.screen {
            if let Some(session) = cast.session
                && !sessions.iter().any(|(s, _)| *s == session)
            {
                sessions.push((session, crate::privacy::cast_stop(cast)));
            }
        }
        if sessions.is_empty() {
            col.note("Stop it from the app that's sharing.");
        } else {
            col.gap(4.0);
            let one = sessions.len() == 1;
            let buttons = sessions.into_iter().take(3).map(|(session, stop)| (if one { tr("Stop sharing").to_string() } else { stop }, false, send(Command::StopCast(session)))).collect();
            col.buttons("privacy.stop", buttons);
        }
    }
}

pub(super) fn tray(col: &mut Col, id: &str) {
    let model = col.ctx.model;
    let title = model.tray.iter().find(|i| i.id == id).map(|i| i.title.clone()).unwrap_or_default();
    let Some(entries) = model.menus.get(id) else {
        col.title("tray.title", &title, "");
        col.note("…");
        return;
    };
    // Walk down to the submenu being shown
    let mut level: &[MenuEntry] = entries;
    let path = col.ctx.state.tray_path.clone();
    let mut depth = 0;
    for step in &path {
        match level.iter().find(|e| e.id == *step) {
            Some(entry) if !entry.children.is_empty() => {
                level = &entry.children;
                depth += 1;
            }
            _ => break,
        }
    }
    if depth > 0 {
        let parent = path[..depth - 1].to_vec();
        col.row("tray.back", Some("caret-left"), "Back", "", Mark::None, true, Some(Action::Submenu(parent)));
        col.separator();
    } else if level.is_empty() {
        col.title("tray.title", &title, "");
        col.note("This app's menu is empty");
        return;
    }
    let mut last_separator = true;
    for entry in level {
        if entry.separator {
            if !last_separator {
                col.separator();
                last_separator = true;
            }
            continue;
        }
        if entry.label.is_empty() {
            continue;
        }
        last_separator = false;
        let key = format!("tray.entry.{}", entry.id);
        if !entry.children.is_empty() {
            let mut deeper = path[..depth].to_vec();
            deeper.push(entry.id);
            col.row(&key, None, &entry.label, "›", Mark::None, entry.enabled, Some(Action::Submenu(deeper)));
            continue;
        }
        let mark = match entry.toggle.as_str() {
            "checkmark" => Mark::Check(entry.checked),
            "radio" => Mark::Radio(entry.checked),
            _ => Mark::None,
        };
        col.row(&key, None, &entry.label, "", mark, entry.enabled, Some(close_after(Command::TrayMenuClick(id.to_string(), entry.id))));
    }
}
