//! Music players over MPRIS. The bar follows one player: the one picked by hand, else the
//! one playing, else the one it followed before (so pausing doesn't send it elsewhere), else
//! a paused one, else the first.

use super::dbus::{self, Props};
use super::Out;
use crate::model::{Command, Media, Player, Update};
use std::collections::HashMap;
use std::time::{Duration, Instant};
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};
use zbus::Connection;

const PATH: &str = "/org/mpris/MediaPlayer2";
const PLAYER: &str = "org.mpris.MediaPlayer2.Player";
/// How long a player has to answer before the others go on without it.
const PATIENCE: Duration = Duration::from_secs(1);

struct Mpris {
    bus: Connection,
    players: Vec<Player>,
    track_ids: HashMap<String, String>,
    remembered: Option<String>,
    chosen: Option<String>,
    /// Players that hang (bus name → its owner): left out, so they don't hold up the rest,
    /// until they answer (`answered`) or say something.
    hung: HashMap<String, String>,
    answered: UnboundedSender<String>,
}

/// A player from its properties, and its track's id (for seeking) if it has one.
fn player_from(bus_name: &str, identity: String, props: &Props) -> (Player, Option<String>) {
    let status = dbus::text(props, "PlaybackStatus");
    let mut track_id = None;
    let mut player = Player {
        bus: bus_name.to_string(),
        identity,
        playing: status == "Playing",
        paused: status == "Paused",
        position: dbus::number(props, "Position") as i64,
        position_at: Some(Instant::now()),
        rate: props.get("Rate").and_then(|v| dbus::as_f64(v)).unwrap_or(1.0),
        can_next: dbus::flag(props, "CanGoNext"),
        can_previous: dbus::flag(props, "CanGoPrevious"),
        ..Default::default()
    };
    if let Some(metadata) = props.get("Metadata") {
        let metadata = dbus::dict(metadata);
        let text = |key: &str| metadata.get(key).and_then(|v| dbus::as_str(v)).unwrap_or_default();
        player.title = text("xesam:title");
        player.artist = metadata.get("xesam:artist").map(|v| dbus::as_strings(v).join(", ")).unwrap_or_default();
        player.album = text("xesam:album");
        player.art_url = text("mpris:artUrl");
        player.length = metadata.get("mpris:length").and_then(|v| dbus::as_f64(v)).unwrap_or(0.0) as i64;
        let track = text("mpris:trackid");
        if !track.is_empty() {
            track_id = Some(track);
        }
    }
    (player, track_id)
}

/// Asks one player what it is and what it plays: `Err` when it hangs, `Ok(None)` when it's gone.
async fn read_player(bus: &Connection, name: &str) -> Result<Option<(Player, Option<String>)>, tokio::time::error::Elapsed> {
    tokio::time::timeout(PATIENCE, async {
        let props = dbus::get_all(bus, name, PATH, PLAYER).await?;
        let identity = dbus::get(bus, name, PATH, "org.mpris.MediaPlayer2", "Identity")
            .await
            .and_then(|v| dbus::as_str(&v))
            .unwrap_or_else(|| name.trim_start_matches("org.mpris.MediaPlayer2.").split('.').next().unwrap_or("").to_string());
        Some(player_from(name, identity, &props))
    })
    .await
}

impl Mpris {
    async fn names(&self) -> Vec<String> {
        let Ok(proxy) = zbus::fdo::DBusProxy::new(&self.bus).await else { return Vec::new() };
        let mut names: Vec<String> = proxy
            .list_names()
            .await
            .unwrap_or_default()
            .into_iter()
            .map(|n| n.to_string())
            .filter(|n| n.starts_with("org.mpris.MediaPlayer2."))
            .collect();
        names.sort();
        names
    }

    async fn refresh(&mut self) {
        let names = self.names().await;
        self.hung.retain(|name, _| names.contains(name));
        // All at once, so one that hangs costs the others `PATIENCE` at most, and only once
        let mut asking = tokio::task::JoinSet::new();
        for name in names.into_iter().filter(|n| !self.hung.contains_key(n)) {
            let bus = self.bus.clone();
            asking.spawn(async move { (read_player(&bus, &name).await, name) });
        }
        let mut players = Vec::new();
        while let Some(asked) = asking.join_next().await {
            match asked {
                // A player with nothing to show isn't one
                Ok((Ok(Some((player, track))), name)) if !player.title.is_empty() => {
                    if let Some(track) = track {
                        self.track_ids.insert(name, track);
                    }
                    players.push(player);
                }
                Ok((Err(_), name)) => self.wait_for(name).await,
                _ => {}
            }
        }
        // As the bus lists them, whoever answered first
        players.sort_by(|a, b| a.bus.cmp(&b.bus));
        self.players = players;
    }

    /// Leaves a player that hangs out of it until it answers.
    async fn wait_for(&mut self, name: String) {
        log::info!("{name} hangs: the other players go on without it");
        let owner = match (zbus::fdo::DBusProxy::new(&self.bus).await, zbus::names::BusName::try_from(name.as_str())) {
            (Ok(proxy), Ok(name)) => proxy.get_name_owner(name).await.map(|o| o.to_string()).unwrap_or_default(),
            _ => String::new(),
        };
        self.hung.insert(name.clone(), owner);
        let (bus, answered) = (self.bus.clone(), self.answered.clone());
        tokio::spawn(async move {
            dbus::get_all_patiently(&bus, &name, PATH, PLAYER).await;
            let _ = answered.send(name);
        });
    }

    fn media(&mut self) -> Media {
        let find = |test: &dyn Fn(&Player) -> bool| self.players.iter().position(test);
        let chosen = self.chosen.clone();
        let remembered = self.remembered.clone();
        let current = find(&|p| Some(&p.bus) == chosen.as_ref())
            .or_else(|| find(&|p| p.playing))
            .or_else(|| find(&|p| Some(&p.bus) == remembered.as_ref()))
            .or_else(|| find(&|p| p.paused))
            .or(if self.players.is_empty() { None } else { Some(0) });
        self.remembered = current.map(|i| self.players[i].bus.clone());
        Media { players: self.players.clone(), current }
    }

    /// Tells a player something without waiting for it: it may take its time, or hang.
    fn call(&self, player: String, method: &'static str) {
        let bus = self.bus.clone();
        tokio::spawn(async move { dbus::call(&bus, &player, PATH, PLAYER, method, &()).await });
    }

    fn command(&mut self, command: Command, out: &Out) {
        match command {
            Command::MediaPlayPause(bus) => self.call(bus, "PlayPause"),
            Command::MediaNext(bus) => self.call(bus, "Next"),
            Command::MediaPrevious(bus) => self.call(bus, "Previous"),
            Command::MediaSeek(player, position) => {
                if let Some(track) = self.track_ids.get(&player).cloned()
                    && let Ok(track) = zbus::zvariant::OwnedObjectPath::try_from(track)
                {
                    let bus = self.bus.clone();
                    tokio::spawn(async move { dbus::call(&bus, &player, PATH, PLAYER, "SetPosition", &(track, position)).await });
                }
            }
            Command::MediaChoose(bus) => {
                self.chosen = Some(bus);
                let media = self.media();
                out.send(Update::Media(media));
            }
            Command::FetchArt(url) => {
                let out = out.clone();
                tokio::spawn(async move {
                    if let Some(image) = fetch_art(&url).await {
                        out.send(Update::Art(url, image));
                    }
                });
            }
            _ => {}
        }
    }
}

/// A cover from a file, or downloaded once with curl into the cache.
async fn fetch_art(url: &str) -> Option<std::sync::Arc<crate::model::Image>> {
    let path = if let Some(path) = url.strip_prefix("file://") {
        std::path::PathBuf::from(percent_decode(path))
    } else if url.starts_with("http://") || url.starts_with("https://") {
        let cache = std::env::var_os("XDG_CACHE_HOME")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| crate::config::home().join(".cache"))
            .join("asterism")
            .join("art");
        std::fs::create_dir_all(&cache).ok()?;
        use std::hash::{Hash, Hasher};
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        url.hash(&mut hasher);
        let file = cache.join(format!("{:016x}", hasher.finish()));
        if !file.exists() {
            // Fetched under another name and renamed when whole: a download cut short (the shell
            // restarted mid-way) would otherwise stay as the song's art for good
            let part = file.with_extension("part");
            let ok = tokio::process::Command::new("curl")
                .args(["-sfL", "--max-time", "10", "--max-filesize", "8000000", "-o"])
                .arg(&part)
                .arg(url)
                .status()
                .await
                .is_ok_and(|status| status.success());
            if !ok || std::fs::rename(&part, &file).is_err() {
                let _ = std::fs::remove_file(&part);
                return None;
            }
        }
        file
    } else {
        return None;
    };
    tokio::task::spawn_blocking(move || crate::images::load(&path, 256)).await.ok()?
}

fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        // Bytes, not a slice of the text: the two after a % may cut through a character (a
        // panic), and from_str_radix alone would take a sign ("%+f")
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && bytes[i + 1].is_ascii_hexdigit()
            && bytes[i + 2].is_ascii_hexdigit()
        {
            let hex = |b: u8| (b as char).to_digit(16).unwrap_or(0) as u8;
            out.push(hex(bytes[i + 1]) << 4 | hex(bytes[i + 2]));
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

pub async fn run(out: Out, bus: Connection, mut commands: UnboundedReceiver<Command>) {
    let (answered, mut answers) = unbounded_channel();
    let mut mpris = Mpris { bus: bus.clone(), players: Vec::new(), track_ids: HashMap::new(), remembered: None, chosen: None, hung: HashMap::new(), answered };
    mpris.refresh().await;
    out.send(Update::Media(mpris.media()));

    let rules = vec![
        dbus::rule()
            .interface("org.freedesktop.DBus.Properties")
            .and_then(|r| r.member("PropertiesChanged"))
            .and_then(|r| r.path(PATH))
            .map(|r| r.build()),
        dbus::rule().interface(PLAYER).and_then(|r| r.member("Seeked")).map(|r| r.build()),
        dbus::rule()
            .sender("org.freedesktop.DBus")
            .and_then(|r| r.member("NameOwnerChanged"))
            .and_then(|r| r.arg0ns("org.mpris.MediaPlayer2"))
            .map(|r| r.build()),
    ];
    let mut signals = dbus::watch(&bus, rules).await;

    let mut pending = false;
    loop {
        let settle = tokio::time::sleep(Duration::from_millis(if pending { 80 } else { 3_600_000 }));
        tokio::select! {
            Some(message) = signals.recv() => {
                // One that hung speaks again
                if !mpris.hung.is_empty()
                    && let Some(sender) = message.header().sender()
                {
                    mpris.hung.retain(|_, owner| owner != sender.as_str());
                }
                pending = true;
            }
            Some(name) = answers.recv() => {
                if mpris.hung.remove(&name).is_some() {
                    pending = true;
                }
            }
            Some(command) = commands.recv() => mpris.command(command, &out),
            _ = settle, if pending => {
                pending = false;
                mpris.refresh().await;
                out.send(Update::Media(mpris.media()));
            }
        }
    }
}
