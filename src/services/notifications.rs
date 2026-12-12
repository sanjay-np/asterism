//! Notifications. The bar is the notification daemon (org.freedesktop.Notifications) when no
//! other one runs: it keeps them, shows them as pop-ups and in its centre, and runs their
//! actions. When another daemon holds the name and it's SwayNotificationCenter, the bar shows
//! its count and opens its panel instead.

use super::Out;
use super::dbus;
use crate::config::AppRule;
use crate::model::{Command, Image, Notification, Notifications, Update};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};
use zbus::Connection;
use zbus::object_server::SignalEmitter;
use zbus::zvariant::{OwnedValue, Value};

const NAME: &str = "org.freedesktop.Notifications";
const PATH: &str = "/org/freedesktop/Notifications";
/// How many the centre keeps.
const KEEP: usize = 100;

/// Why a notification closed, as the spec numbers it.
mod reason {
    pub const EXPIRED: u32 = 1;
    pub const DISMISSED: u32 = 2;
    pub const CLOSED: u32 = 3;
    /// The spec's "undefined": pushed out of a full store.
    pub const OTHER: u32 = 4;
}

#[derive(Default)]
struct Store {
    next_id: u32,
    list: Vec<Notification>,
    quiet: bool,
}

enum Change {
    /// Arrived or replaced: show it.
    Toast(u32),
    Refresh,
}

struct Daemon {
    store: Arc<Mutex<Store>>,
    changes: UnboundedSender<Change>,
    /// App name (lower case) → what to do with its notifications.
    rules: Arc<Mutex<HashMap<String, AppRule>>>,
}

/// What a rule says for this app, by its name or its desktop file's.
fn rule_for(rules: &HashMap<String, AppRule>, app: &str, entry: &str) -> AppRule {
    [app, entry].iter().filter(|n| !n.is_empty()).find_map(|n| rules.get(&n.to_lowercase()).copied()).unwrap_or_default()
}

/// "<b>Hi</b> &amp; welcome" → "Hi & welcome": the bar shows plain text.
/// Only the spec's own tags are taken out: we don't offer markup, so most bodies are plain text,
/// where "a < b and c > d" must stay as it is.
fn plain(text: &str) -> String {
    const TAGS: [&str; 6] = ["b", "i", "u", "a", "img", "br"];
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('<') {
        out.push_str(&rest[..at]);
        let after = &rest[at + 1..];
        let tag = after.find('>').map(|end| &after[..end]).filter(|inside| {
            let name = inside.trim_start_matches('/').trim_end_matches('/');
            let name = name.split(char::is_whitespace).next().unwrap_or("");
            TAGS.iter().any(|t| t.eq_ignore_ascii_case(name))
        });
        match tag {
            Some(inside) => rest = &after[inside.len() + 1..],
            None => {
                out.push('<');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&#39;", "'").replace("&amp;", "&").trim().to_string()
}

/// The (iiibiiay) picture some notifications carry, as premultiplied RGBA.
fn raw_image(value: &Value<'_>) -> Option<Arc<Image>> {
    let Value::Structure(s) = dbus::inner(value) else { return None };
    let f = s.fields();
    let number = |i: usize| f.get(i).and_then(|v| dbus::as_f64(v)).unwrap_or(0.0) as usize;
    let (width, height, stride) = (number(0), number(1), number(2));
    let alpha = f.get(3).and_then(|v| dbus::as_bool(v)).unwrap_or(false);
    let channels = number(5);
    let bytes = f.get(6).map(dbus::as_bytes).unwrap_or_default();
    // What an app says about its picture is checked before any memory is set aside for it: a
    // stride of 0 with a huge height once passed the length check with three bytes, then asked
    // for gigabytes
    const MOST: usize = 4096;
    if !(1..=MOST).contains(&width) || !(1..=MOST).contains(&height) || !(3..=4).contains(&channels) || stride < width * channels || bytes.len() < stride * (height - 1) + width * channels {
        return None;
    }
    let mut data = Vec::with_capacity(width * height * 4);
    for y in 0..height {
        for x in 0..width {
            let p = &bytes[y * stride + x * channels..];
            let a = if alpha && channels >= 4 { p[3] as u32 } else { 255 };
            data.extend_from_slice(&[(p[0] as u32 * a / 255) as u8, (p[1] as u32 * a / 255) as u8, (p[2] as u32 * a / 255) as u8, a as u8]);
        }
    }
    let image = Image::new(width as u32, height as u32, data);
    // Big avatars and covers are cut down to what a card shows
    if width > 96 || height > 96 {
        let pixmap = tiny_skia::Pixmap::from_vec(image.data.clone(), tiny_skia::IntSize::from_wh(width as u32, height as u32)?)?;
        let png = pixmap.encode_png().ok()?;
        return crate::images::decode(&png, 96);
    }
    Some(image)
}

/// A file path, a file:// URL or an icon name, as a picture.
fn picture_from(name: &str) -> Option<Arc<Image>> {
    let name = name.trim();
    if name.is_empty() {
        return None;
    }
    let path = name.strip_prefix("file://").unwrap_or(name);
    if path.starts_with('/') {
        return crate::images::load(std::path::Path::new(path), 96);
    }
    crate::images::find_icon(path, 64, None).and_then(|p| crate::images::load(&p, 64))
}

fn text_hint(hints: &HashMap<String, OwnedValue>, keys: &[&str]) -> String {
    keys.iter().find_map(|k| hints.get(*k).and_then(|v| dbus::as_str(v))).unwrap_or_default()
}

#[zbus::interface(name = "org.freedesktop.Notifications")]
impl Daemon {
    fn get_capabilities(&self) -> Vec<&str> {
        vec!["actions", "body", "icon-static", "persistence"]
    }

    #[allow(clippy::too_many_arguments)]
    async fn notify(
        &self,
        app_name: String,
        replaces_id: u32,
        app_icon: String,
        summary: String,
        body: String,
        actions: Vec<String>,
        hints: HashMap<String, OwnedValue>,
        expire_timeout: i32,
        #[zbus(signal_emitter)] emitter: SignalEmitter<'_>,
    ) -> u32 {
        // The picture: the one it carries, else its image path, its icon, its app's icon
        let carried = ["image-data", "image_data", "icon_data"].iter().find_map(|k| hints.get(*k)).and_then(|v| raw_image(v));
        let path = text_hint(&hints, &["image-path", "image_path"]);
        let entry = text_hint(&hints, &["desktop-entry"]);
        let rule = rule_for(&self.rules.lock().unwrap(), &app_name, &entry);
        if rule == AppRule::Discard {
            // Dropped, as asked: the app still gets an id, nothing is kept or shown
            let mut store = self.store.lock().unwrap();
            store.next_id = store.next_id.wrapping_add(1).max(1);
            return store.next_id;
        }
        let image = match carried {
            Some(image) => Some(image),
            None => tokio::task::spawn_blocking(move || {
                picture_from(&path)
                    .or_else(|| picture_from(&app_icon))
                    .or_else(|| crate::images::app(&entry).and_then(|a| picture_from(&a.icon)))
            })
            .await
            .ok()
            .flatten(),
        };
        let urgency = hints.get("urgency").and_then(|v| dbus::as_f64(v)).unwrap_or(1.0) as u8;
        let flag = |key: &str| hints.get(key).and_then(|v| dbus::as_bool(v)).unwrap_or(false);
        let (id, pushed_out) = {
            let mut store = self.store.lock().unwrap();
            let id = if replaces_id != 0 && store.list.iter().any(|n| n.id == replaces_id) {
                replaces_id
            } else {
                store.next_id = store.next_id.wrapping_add(1).max(1);
                store.next_id
            };
            let notification = Notification {
                id,
                app: app_name,
                summary: plain(&summary),
                body: plain(&body),
                image,
                actions: actions.chunks(2).map(|pair| (pair[0].clone(), pair.get(1).cloned().unwrap_or_default())).collect(),
                urgency,
                time: chrono::Local::now(),
                timeout: expire_timeout,
                resident: flag("resident"),
                transient: flag("transient"),
            };
            let mut pushed_out = Vec::new();
            match store.list.iter().position(|n| n.id == id) {
                Some(at) => store.list[at] = notification,
                None => {
                    store.list.insert(0, notification);
                    if store.list.len() > KEEP {
                        pushed_out = store.list.split_off(KEEP).into_iter().map(|n| n.id).collect();
                    }
                }
            }
            (id, pushed_out)
        };
        // The oldest, pushed out of a full store: their apps are told, as for any other close
        for old in pushed_out {
            let _ = Self::notification_closed(&emitter, old, reason::OTHER).await;
        }
        // Silenced apps go straight to the centre, without a pop-up
        let _ = self.changes.send(if rule == AppRule::Silence { Change::Refresh } else { Change::Toast(id) });
        id
    }

    async fn close_notification(&self, id: u32, #[zbus(signal_emitter)] emitter: SignalEmitter<'_>) {
        let removed = {
            let mut store = self.store.lock().unwrap();
            let before = store.list.len();
            store.list.retain(|n| n.id != id);
            store.list.len() != before
        };
        if removed {
            let _ = Self::notification_closed(&emitter, id, reason::CLOSED).await;
            let _ = self.changes.send(Change::Refresh);
        }
    }

    fn get_server_information(&self) -> (String, String, String, String) {
        ("asterism".into(), "ETEA".into(), env!("CARGO_PKG_VERSION").into(), "1.2".into())
    }

    #[zbus(signal)]
    async fn notification_closed(emitter: &SignalEmitter<'_>, id: u32, reason: u32) -> zbus::Result<()>;

    #[zbus(signal)]
    async fn action_invoked(emitter: &SignalEmitter<'_>, id: u32, action_key: &str) -> zbus::Result<()>;
}

fn snapshot(store: &Store) -> Notifications {
    Notifications { available: true, own: true, count: store.list.len() as u32, quiet: store.quiet, list: store.list.clone() }
}

/// Takes one out of the store, saying why.
async fn close(bus: &Connection, store: &Arc<Mutex<Store>>, id: u32, why: u32) {
    let removed = {
        let mut store = store.lock().unwrap();
        let before = store.list.len();
        store.list.retain(|n| n.id != id);
        store.list.len() != before
    };
    if removed && let Ok(emitter) = SignalEmitter::new(bus, PATH) {
        let _ = Daemon::notification_closed(&emitter, id, why).await;
    }
}

async fn daemon(out: Out, bus: Connection, mut commands: UnboundedReceiver<Command>) -> Result<(), UnboundedReceiver<Command>> {
    let store = Arc::new(Mutex::new(Store::default()));
    let rules = Arc::new(Mutex::new(HashMap::new()));
    let (changes, mut changed) = unbounded_channel();
    if bus.object_server().at(PATH, Daemon { store: store.clone(), changes, rules: rules.clone() }).await.is_err() {
        return Err(commands);
    }
    let flags = zbus::fdo::RequestNameFlags::DoNotQueue.into();
    if !matches!(bus.request_name_with_flags(NAME, flags).await, Ok(zbus::fdo::RequestNameReply::PrimaryOwner)) {
        let _ = bus.object_server().remove::<Daemon, _>(PATH).await;
        log::info!("notifications: another daemon is running, leaving them to it");
        return Err(commands);
    }
    log::info!("notifications: the bar is the notification daemon");
    let publish = |store: &Arc<Mutex<Store>>| out.send(Update::Notifications(snapshot(&store.lock().unwrap())));
    publish(&store);
    loop {
        tokio::select! {
            Some(change) = changed.recv() => {
                publish(&store);
                if let Change::Toast(id) = change {
                    out.send(Update::Toast(id));
                }
            }
            Some(command) = commands.recv() => {
                match command {
                    Command::NotificationInvoke(id, key) => {
                        let resident = store.lock().unwrap().list.iter().find(|n| n.id == id).is_some_and(|n| n.resident);
                        if let Ok(emitter) = SignalEmitter::new(&bus, PATH) {
                            let _ = Daemon::action_invoked(&emitter, id, &key).await;
                        }
                        if !resident {
                            close(&bus, &store, id, reason::DISMISSED).await;
                        }
                    }
                    Command::NotificationDismiss(id) => close(&bus, &store, id, reason::DISMISSED).await,
                    Command::NotificationExpired(id) => {
                        let transient = store.lock().unwrap().list.iter().find(|n| n.id == id).is_some_and(|n| n.transient);
                        if transient {
                            close(&bus, &store, id, reason::EXPIRED).await;
                        }
                    }
                    Command::NotificationsClear => {
                        let ids: Vec<u32> = store.lock().unwrap().list.iter().map(|n| n.id).collect();
                        for id in ids {
                            close(&bus, &store, id, reason::DISMISSED).await;
                        }
                    }
                    Command::NotificationsQuiet => {
                        let mut store = store.lock().unwrap();
                        store.quiet = !store.quiet;
                    }
                    Command::NotificationRules(new) => *rules.lock().unwrap() = new,
                    _ => {}
                }
                publish(&store);
            }
        }
    }
}

async fn swaync(args: &[&str]) {
    let _ = tokio::process::Command::new("swaync-client").args(args).stdin(std::process::Stdio::null()).status().await;
}

pub async fn run(out: Out, bus: Option<Connection>, own: bool, commands: UnboundedReceiver<Command>) {
    let mut commands = commands;
    if own && let Some(bus) = bus {
        match daemon(out.clone(), bus, commands).await {
            Ok(()) => return,
            Err(back) => commands = back,
        }
    }
    if !crate::config::command_available("swaync-client") {
        out.send(Update::Notifications(Notifications::default()));
        while commands.recv().await.is_some() {}
        return;
    }
    loop {
        // One JSON line per change: {"text": "3", "alt": "dnd-notification", ...}
        let child = super::child("swaync-client").args(["--subscribe-waybar", "--skip-wait"]).stdout(std::process::Stdio::piped()).spawn();
        let Ok(mut child) = child else { return };
        let mut lines = BufReader::new(child.stdout.take().expect("piped")).lines();
        loop {
            tokio::select! {
                line = lines.next_line() => match line {
                    Ok(Some(line)) => {
                        let Ok(value) = serde_json::from_str::<serde_json::Value>(&line) else { continue };
                        let alt = value.get("alt").and_then(|v| v.as_str()).unwrap_or("");
                        let count = value.get("text").and_then(|v| v.as_str()).and_then(|t| t.trim().parse().ok()).unwrap_or(0);
                        out.send(Update::Notifications(Notifications { available: true, count, quiet: alt.starts_with("dnd"), ..Default::default() }));
                    }
                    _ => break,
                },
                Some(command) = commands.recv() => match command {
                    Command::NotificationsToggle => swaync(&["--toggle-panel", "--skip-wait"]).await,
                    Command::NotificationsQuiet => swaync(&["--toggle-dnd", "--skip-wait"]).await,
                    _ => {}
                },
            }
        }
        let _ = child.kill().await;
        out.send(Update::Notifications(Notifications::default()));
        tokio::time::sleep(Duration::from_secs(5)).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_lying_about_its_size_is_refused() {
        let picture = |w: i32, h: i32, stride: i32, bytes: Vec<u8>| Value::from((w, h, stride, false, 8i32, 3i32, bytes));
        // 2×1, three bytes a pixel: read
        assert!(raw_image(&picture(2, 1, 6, vec![255, 0, 0, 0, 255, 0])).is_some());
        // A stride of 0 and a huge height: three bytes would have passed, then gigabytes asked for
        assert!(raw_image(&picture(1, 1 << 30, 0, vec![1, 2, 3])).is_none());
        assert!(raw_image(&picture(2, 1, 6, vec![255, 0, 0])).is_none());
        assert!(raw_image(&picture(-2, 1, 6, vec![0; 6])).is_none());
    }

    #[test]
    fn takes_out_markup_but_not_comparisons() {
        assert_eq!(plain("<b>Hi</b> &amp; <i>welcome</i><br/>"), "Hi & welcome");
        assert_eq!(plain("<a href=\"https://x.org\">link</a> <img src=\"a.png\" alt=\"\"/>"), "link");
        assert_eq!(plain("if a < b and c > d"), "if a < b and c > d");
        assert_eq!(plain("x <3 y"), "x <3 y");
        assert_eq!(plain("&lt;b&gt; stays"), "<b> stays");
    }

    #[test]
    fn rules_match_by_name_or_desktop_file() {
        let rules: HashMap<String, AppRule> = [("spotify".to_string(), AppRule::Silence), ("discord".to_string(), AppRule::Discard)].into();
        assert_eq!(rule_for(&rules, "Spotify", ""), AppRule::Silence);
        assert_eq!(rule_for(&rules, "", "discord"), AppRule::Discard);
        assert_eq!(rule_for(&rules, "Firefox", "firefox"), AppRule::Allow);
    }
}
