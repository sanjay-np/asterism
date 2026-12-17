//! Phones through KDE Connect's daemon (`kdeconnectd`, session bus): which are paired and in
//! reach, their battery, and a few things to ask of them (ring, ping, take the clipboard).
//! Pairing itself and sharing files stay KDE Connect's own app's. Written against its D-Bus
//! interface as documented (`/modules/kdeconnect`, a device per path under `devices/`, one
//! interface per plugin), not tried against a real phone yet.

use super::Out;
use super::dbus;
use crate::model::{Command, Phone, PhoneAsk, Update};
use std::time::Duration;
use tokio::sync::mpsc::UnboundedReceiver;
use zbus::Connection;

const NAME: &str = "org.kde.kdeconnect";
const DAEMON: &str = "/modules/kdeconnect";

fn device_path(id: &str) -> String {
    format!("{DAEMON}/devices/{id}")
}

/// The interface and method behind each ask, on the plugin's own path.
fn ask_call(ask: PhoneAsk) -> (&'static str, &'static str, &'static str) {
    match ask {
        PhoneAsk::Ring => ("findmyphone", "org.kde.kdeconnect.device.findmyphone", "ring"),
        PhoneAsk::Ping => ("ping", "org.kde.kdeconnect.device.ping", "sendPing"),
        PhoneAsk::Clipboard => ("clipboard", "org.kde.kdeconnect.device.clipboard", "sendClipboard"),
    }
}

/// Whether the daemon is there. Asked before anything else: a call to a name no one holds
/// would have the bus start it, again and again after you'd quit it.
async fn running(bus: &Connection) -> bool {
    let Ok(proxy) = zbus::fdo::DBusProxy::new(bus).await else { return false };
    let Ok(name) = zbus::names::BusName::try_from(NAME) else { return false };
    proxy.name_has_owner(name).await.unwrap_or(false)
}

/// The ids of paired devices (`devices(onlyReachable, onlyPaired)`), or none when the daemon
/// isn't there.
async fn paired(bus: &Connection) -> Option<Vec<String>> {
    let reply = bus.call_method(Some(NAME), DAEMON, Some("org.kde.kdeconnect.daemon"), "devices", &(false, true)).await.ok()?;
    reply.body().deserialize::<Vec<String>>().ok()
}

async fn read(bus: &Connection) -> Vec<Phone> {
    if !running(bus).await {
        return Vec::new();
    }
    let Some(ids) = paired(bus).await else { return Vec::new() };
    let mut phones = Vec::new();
    for id in ids {
        let path = device_path(&id);
        let Some(device) = dbus::get_all(bus, NAME, &path, "org.kde.kdeconnect.device").await else { continue };
        let mut phone = Phone { name: dbus::text(&device, "name"), kind: dbus::text(&device, "type"), reachable: dbus::flag(&device, "isReachable"), charge: -1, charging: false, id };
        if phone.name.is_empty() {
            phone.name = "Phone".into();
        }
        if phone.reachable
            && let Some(battery) = dbus::get_all(bus, NAME, &format!("{path}/battery"), "org.kde.kdeconnect.device.battery").await
            && battery.contains_key("charge")
        {
            phone.charge = dbus::number(&battery, "charge") as i32;
            phone.charging = dbus::flag(&battery, "isCharging");
        }
        phones.push(phone);
    }
    // In reach first, then by name
    phones.sort_by(|a, b| b.reachable.cmp(&a.reachable).then_with(|| a.name.cmp(&b.name)));
    phones
}

pub async fn run(out: Out, bus: Connection, mut commands: UnboundedReceiver<Command>) {
    // Nothing is asked until `[phone] enabled` is known
    let mut wanted = false;
    let mut current: Vec<Phone> = Vec::new();
    // The daemon's own signals (a device added, reachable, its battery), and it coming or going
    let rules = vec![
        dbus::rule().sender(NAME).map(|r| r.build()),
        dbus::rule().member("NameOwnerChanged").and_then(|r| r.arg(0, NAME)).map(|r| r.build()),
    ];
    let mut signals = dbus::watch(&bus, rules).await;
    let mut pending = false;
    // A phone's battery is sent when it changes, but not every version signals it: a slow look
    let mut ticker = tokio::time::interval(Duration::from_secs(60));
    ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    loop {
        let settle = tokio::time::sleep(Duration::from_millis(if pending { 300 } else { 3_600_000 }));
        tokio::select! {
            Some(_) = signals.recv() => pending = wanted,
            _ = ticker.tick(), if wanted => pending = true,
            Some(command) = commands.recv() => match command {
                Command::WatchPhones(on) => {
                    wanted = on;
                    pending = on;
                    if !on && !current.is_empty() {
                        current.clear();
                        out.send(Update::Phones(Vec::new()));
                    }
                }
                Command::Phone(id, ask) if running(&bus).await => {
                    let (plugin, interface, method) = ask_call(ask);
                    dbus::call(&bus, NAME, &format!("{}/{plugin}", device_path(&id)), interface, method, &()).await;
                }
                _ => {}
            },
            _ = settle, if pending => {
                pending = false;
                let now = read(&bus).await;
                if now != current {
                    current = now;
                    out.send(Update::Phones(current.clone()));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn asks_go_to_their_plugins() {
        assert_eq!(device_path("abc_123"), "/modules/kdeconnect/devices/abc_123");
        assert_eq!(ask_call(PhoneAsk::Ring), ("findmyphone", "org.kde.kdeconnect.device.findmyphone", "ring"));
        assert_eq!(ask_call(PhoneAsk::Ping).2, "sendPing");
        assert_eq!(ask_call(PhoneAsk::Clipboard).2, "sendClipboard");
    }
}
