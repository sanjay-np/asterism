//! What the bar holds and how it looks, read from `~/.config/asterism/config.toml`.
//! Every field has a default, so an empty file (or none at all) gives ETEA's own bar.

use serde::Deserialize;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum BarStyle {
    /// Asterism's own: a slim solid strip along the edge with a hairline under it; menus and
    /// panels float just off it as outlined cards.
    #[default]
    #[serde(alias = "hairline")]
    Line,
    /// A thin frame around the screen with rounded inner corners; the bar is its top edge, and
    /// menus and panels hang from it like drawers.
    Frame,
    /// The bar as one rounded surface floating off the edge.
    #[serde(alias = "band")]
    Floating,
    /// Each end of the bar and its middle on a pill of their own.
    Islands,
    /// No surface at all: the bar straight on the wallpaper.
    #[serde(alias = "sky")]
    Transparent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum BarSize {
    Compact,
    #[default]
    Normal,
    Large,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Position {
    #[default]
    Top,
    Bottom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum PageStyle {
    /// A dot per workspace, the busy ones joined by a thin line.
    #[default]
    #[serde(alias = "constellation")]
    Dots,
    /// The workspace number, the one you're on in an accent pill.
    Numbers,
    /// The number in kanji (一 二 三…), the one you're on in the accent with a bōten dot over it.
    Kanji,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum MediaTitle {
    /// Title and artist glide by when they don't fit.
    #[default]
    Scroll,
    /// Title only, cut short.
    Short,
    /// Just the note.
    Off,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct Layout {
    pub left: Vec<String>,
    pub center: Vec<String>,
    pub right: Vec<String>,
}

impl Default for Layout {
    fn default() -> Self {
        Self {
            left: vec!["launcher".into(), "pages".into()],
            center: vec!["resources".into(), "clock".into(), "day".into(), "weather".into(), "media".into()],
            right: vec!["tools".into(), "tray".into(), "status".into()],
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct Clock {
    /// `true` for 24 hours, `false` for 12 hours with AM/PM.
    pub hours24: bool,
    pub seconds: bool,
    /// A chrono/strftime format; an empty string hides the date.
    pub date: String,
}

impl Default for Clock {
    fn default() -> Self {
        Self { hours24: true, seconds: false, date: "%A, %B %-d".into() }
    }
}

/// A little tool in the bar: an icon that runs a command, or one of the built-in toggles.
#[derive(Debug, Clone, Deserialize, Default)]
#[serde(default)]
pub struct Tool {
    /// An icon name from `assets/icons` (like "capture", "picker", "clipboard").
    pub icon: String,
    /// Run through `sh -c`.
    pub command: String,
    pub label: String,
    /// "microphone" or "awake" for the built-in toggles, empty for a plain command.
    pub kind: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct Commands {
    pub settings: String,
    pub lock: String,
    pub suspend: String,
    /// Empty: the compositor's own way out (niri `quit`, Hyprland `exit`).
    pub logout: String,
    pub reboot: String,
    pub poweroff: String,
    pub network: String,
    pub bluetooth: String,
    pub monitor: String,
    pub notifications: String,
}

impl Default for Commands {
    fn default() -> Self {
        Self {
            settings: String::new(),
            lock: "loginctl lock-session".into(),
            suspend: "systemctl suspend".into(),
            logout: String::new(),
            reboot: "systemctl reboot".into(),
            poweroff: "systemctl poweroff".into(),
            network: String::new(),
            bluetooth: String::new(),
            monitor: String::new(),
            notifications: String::new(),
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct NotificationSettings {
    /// Be the notification daemon (when no other one is running).
    pub daemon: bool,
    /// How long a pop-up stays, in seconds, when the app doesn't say. Critical ones stay.
    pub timeout: u32,
    /// How many pop-ups show at once.
    pub max_popups: usize,
    /// Per app (its name, or its desktop file's name): "allow", "silence" (kept in the centre,
    /// no pop-up) or "discard" (dropped). Matched without caring about case.
    pub apps: HashMap<String, AppRule>,
    /// Battery level (percent) for a warning, and for an urgent one; 0 turns it off.
    pub battery_low: u32,
    pub battery_critical: u32,
    /// Level (percent) at which a charging battery counts as full, for a word that it is: below
    /// 100 for a charge limit; 0 turns it off.
    pub battery_full: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum AppRule {
    #[default]
    Allow,
    Silence,
    Discard,
}

impl Default for NotificationSettings {
    fn default() -> Self {
        Self { daemon: true, timeout: 6, max_popups: 4, apps: HashMap::new(), battery_low: 15, battery_critical: 5, battery_full: 100 }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Fit {
    /// Fills the screen, cutting what overflows.
    #[default]
    Cover,
    /// Shows all of it, the planet's sky around.
    Contain,
    Stretch,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct WallpaperSettings {
    /// Draw the wallpaper (turn off to keep another program's).
    pub enabled: bool,
    /// A picture instead of the planet's world.
    pub image: String,
    /// Screens with a picture of their own, by output name (`[wallpaper.screens]`, e.g.
    /// `HDMI-A-1 = "~/Pictures/city.jpg"`); the others show `image`. The colours still grow
    /// from `image`.
    pub screens: std::collections::BTreeMap<String, String>,
    /// Where the wallpaper changer looks for pictures; empty: the picture's own folder, else
    /// ~/Pictures/Wallpapers.
    pub directory: String,
    /// Minutes between changing to another picture from that folder at random; 0 never does.
    pub interval: u32,
    /// The config's own `image`, before a picture chosen in the changer took its place.
    #[serde(skip)]
    pub configured: String,
    pub fit: Fit,
    /// Without a picture: the planet's hills (`true`) or a quiet gradient in the scheme's colours.
    pub world: bool,
    /// How much of the screen's height the hills take, 0 to 0.8.
    pub terrain: f32,
    /// 0 is smooth, 1 is normal, 2 gets wild.
    pub relief: f32,
    /// How many stars, 0 to 2.
    pub stars: f32,
    /// The film grain that keeps gradients from banding, 0 to 2.
    pub grain: f32,
    /// How one picture gives way to the next: random (a different one each time), none, or one
    /// of `transition::NAMES`; and how long it takes, in milliseconds.
    pub transition: String,
    pub transition_ms: u32,
    /// A video or an animated GIF as the `image` plays (off: its first frame stays still).
    pub live: bool,
    /// Frames a second a video plays at, 5 to 60 (a GIF keeps its own timing).
    pub live_fps: u32,
    /// How big a video's frames are decoded (a big GIF's shrunk), in percent of the screen's width and height (25 to
    /// 100); the compositor scales them up. Smaller costs less: everything a frame costs
    /// (converting, the pipe, copying, the compositor's upload) goes with its pixels. 75 by
    /// default: at 50 the twofold stretch was visibly blurred, and measured on a 1080p video it
    /// cost ffmpeg about as much as 75 (its scaler is no quicker at halving).
    pub live_scale: u32,
    /// Plays on battery too (off: the frame on screen stays until the charger's back).
    pub live_battery: bool,
    /// Minutes without input before it stops until you're back; 0 never.
    pub live_idle: u32,
    /// Still on a screen whose front window covers at least this percent of it (the rest shows
    /// only in slivers); 0 never.
    pub live_covered: u32,
}

impl WallpaperSettings {
    /// What one screen shows: its own picture when it has one, else the main one.
    pub fn for_screen(&self, output: &str) -> WallpaperSettings {
        let mut settings = WallpaperSettings { screens: Default::default(), ..self.clone() };
        if let Some(own) = self.screens.get(output).filter(|p| !p.trim().is_empty()) {
            settings.image = own.clone();
        }
        settings
    }

    /// Whether a screen has a picture of its own.
    pub fn own(&self, output: &str) -> bool {
        self.screens.get(output).is_some_and(|p| !p.trim().is_empty())
    }

    /// Whether any of these screens shows the main picture (yes when there are none to ask).
    pub fn main_shows(&self, outputs: &[String]) -> bool {
        outputs.is_empty() || outputs.iter().any(|o| !self.own(o))
    }
}

impl Default for WallpaperSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            image: String::new(),
            screens: Default::default(),
            directory: String::new(),
            interval: 0,
            configured: String::new(),
            fit: Fit::Cover,
            world: false,
            terrain: 0.34,
            relief: 1.0,
            stars: 0.0,
            grain: 1.0,
            transition: "random".into(),
            transition_ms: 1200,
            live: true,
            live_fps: 30,
            live_scale: 75,
            live_battery: false,
            live_idle: 5,
            live_covered: 80,
        }
    }
}

/// Where the weather is for, and in what units.
#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(default)]
pub struct WeatherSettings {
    pub enabled: bool,
    /// A place name; empty takes the city your time zone is named after.
    pub city: String,
    /// Or exact coordinates, which win over the name.
    pub latitude: Option<f64>,
    pub longitude: Option<f64>,
    /// "metric" (°C, km/h) or "imperial" (°F, mph).
    pub units: String,
}

impl Default for WeatherSettings {
    fn default() -> Self {
        Self { enabled: true, city: String::new(), latitude: None, longitude: None, units: "metric".into() }
    }
}

/// What stands on the desktop.
#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct WidgetSettings {
    /// Any of `widgets::KINDS`; empty shows none.
    pub show: Vec<String>,
    /// Song words under what's playing, from LRCLIB (sends the song's name, nothing else).
    pub lyrics: bool,
    /// The photo frame's folder (empty: ~/Pictures), and the minutes each picture stays.
    pub photos: String,
    pub photo_minutes: u32,
    /// What the sticky note says.
    pub note: String,
    /// How solid the widgets' cards are, in percent: 0 is see-through (the words alone on the
    /// wallpaper, with a soft shadow to read by), 100 solid.
    pub opacity: u32,
    /// A hairline round each card.
    pub outline: bool,
    /// The compositor blurs what's behind each card (niri 26+, and others with
    /// ext-background-effect).
    pub blur: bool,
}

impl Default for WidgetSettings {
    fn default() -> Self {
        Self { show: vec!["clock".into(), "weather".into(), "media".into()], lyrics: true, photos: String::new(), photo_minutes: 10, note: String::new(), opacity: 60, outline: true, blur: false }
    }
}

impl WidgetSettings {
    /// The photo frame's folder, as a path.
    pub fn photo_dir(&self) -> PathBuf {
        let dir = self.photos.trim();
        if dir.is_empty() { home().join("Pictures") } else { expand_home(dir) }
    }
}

/// The day panel on the left: where its files go, and whether the top-left corner opens it.
#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct DaySettings {
    /// Where todo.md and notes.md live; empty takes ~/Documents/Asterism.
    pub folder: String,
    pub corner: bool,
}

impl Default for DaySettings {
    fn default() -> Self {
        Self { folder: String::new(), corner: true }
    }
}

/// What the bar's privacy pill shows: the senses an app is using now.
#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(default)]
pub struct PrivacySettings {
    pub microphone: bool,
    pub camera: bool,
    /// Sharing or recording the screen.
    pub screen: bool,
}

impl Default for PrivacySettings {
    fn default() -> Self {
        Self { microphone: true, camera: true, screen: true }
    }
}

/// Weather on the screen (`crate::sky`): snow, rain, leaves or petals falling over the desktop
/// and settling on it, and the season's scenes.
#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(default)]
pub struct SkySettings {
    /// off, snow, rain, leaves, petals, or weather (whatever falls outside, from `[weather]`).
    pub kind: String,
    /// How much falls, in percent (10 to 100).
    pub amount: u32,
    /// Over the windows (clicks still go through); off, only on the wallpaper behind them.
    pub over_windows: bool,
    /// It piles up along the foot of the screen, on the dock and on windows' tops.
    pub settle: bool,
    /// What lies thaws (or withers) slowly, so it never takes over the screen.
    pub melt: bool,
    /// How solid it looks, in percent.
    pub opacity: u32,
    /// Frames a second while things fall (10 to 60).
    pub fps: u32,
    /// Keeps falling on battery, at half the frames; off, it holds still there.
    pub battery: bool,
    /// auto (a fir with fireworks from December 1 to January 8, lanterns and ghosts at Halloween),
    /// off, newyear or halloween.
    pub season: String,
}

impl Default for SkySettings {
    fn default() -> Self {
        Self { kind: "off".into(), amount: 50, over_windows: true, settle: true, melt: true, opacity: 90, fps: 30, battery: true, season: "auto".into() }
    }
}

/// A phone paired through KDE Connect, in the bar's status while it's in reach.
#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(default)]
pub struct PhoneSettings {
    pub enabled: bool,
}

impl Default for PhoneSettings {
    fn default() -> Self {
        Self { enabled: true }
    }
}

/// Where the compositor blurs what's behind the shell (ext-background-effect; the widgets have
/// theirs in `[widgets] blur`).
#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct BlurSettings {
    pub dock: bool,
    /// The app grid.
    pub launcher: bool,
    /// The windows' overview.
    pub overview: bool,
    /// The wallpaper picker.
    pub wallpapers: bool,
    /// The control centre's card.
    pub control: bool,
    /// Notification pop-ups and the notification centre.
    pub notifications: bool,
}

/// The dock at the foot of the screen: hidden until the pointer touches the edge under it.
#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct DockSettings {
    pub enabled: bool,
    /// Apps kept on it, by desktop file id ("firefox", "org.gnome.Nautilus"), in order.
    pub pinned: Vec<String>,
    /// Icon size, logical pixels.
    pub size: u32,
    /// Icons grow under the pointer.
    pub magnify: bool,
    /// An apps button at its start, and the trash at its end.
    pub launcher: bool,
    pub trash: bool,
    /// Down out of sight until the pointer touches the edge; off: always up, windows kept clear of it.
    pub autohide: bool,
    /// Milliseconds the pointer rests on the edge before it comes out (brushing past the edge
    /// on the way to something else doesn't bring it), like the Mac's dock.
    pub show_delay: u32,
    /// Milliseconds it stays after the pointer leaves.
    pub hide_delay: u32,
    /// Open apps that aren't pinned join the pinned ones.
    pub running: bool,
    /// Its look: corners (rounded, small, square, pill), background (card, flat, glass, none),
    /// sitting on the screen's edge rather than just off it, the windows' marks (dots, line,
    /// none), and thin lines between its groups.
    pub corners: String,
    pub background: String,
    /// Which edge of the screen it sits on: bottom, top, left or right.
    pub position: String,
    pub attached: bool,
    pub indicator: String,
    pub separators: bool,
}

impl Default for DockSettings {
    fn default() -> Self {
        Self { enabled: true, pinned: Vec::new(), size: 44, magnify: true, launcher: true, trash: true, autohide: true, show_delay: 200, hide_delay: 600, running: true, corners: "rounded".into(), background: "card".into(), position: "bottom".into(), attached: false, indicator: "dots".into(), separators: true }
    }
}

/// The pets on the screen.
#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct PetSettings {
    /// Every pet, as many as you like: "cat", or with its coat, "cat:ginger" (`pet::draw::coats`).
    /// Not there at all, the older `animal` and `friend` keys say (an empty list is no pets).
    pub pets: Option<Vec<String>>,
    /// The first pet, before `pets`: cat, fox, bird, panda, tiger, lion, or none.
    pub animal: String,
    /// Its coat (`pet::draw::coats`): empty is the animal's own first one.
    pub coat: String,
    /// It speaks now and then (meows, purrs, chirps), and how loud, in percent.
    pub sounds: bool,
    pub volume: u32,
    /// How big, in percent (70 to 140).
    pub size: u32,
    /// A second pet, and its coat, before `pets`.
    pub friend: String,
    pub friend_coat: String,
    /// Where their bed is, in thousandths of the screen's width; below 0, no bed.
    pub bed: i64,
}

impl Default for PetSettings {
    fn default() -> Self {
        Self { pets: None, animal: "none".into(), coat: String::new(), sounds: true, volume: 40, size: 100, friend: "none".into(), friend_coat: String::new(), bed: -1 }
    }
}

impl PetSettings {
    /// The pets as written, one entry each ("animal" or "animal:coat"): the `pets` list, or the
    /// older two keys turned into one. Entries keep their places (a pet is known by its place),
    /// even ones naming no animal there is.
    pub fn entries(&self) -> Vec<String> {
        if let Some(list) = &self.pets {
            return list.clone();
        }
        [(&self.animal, &self.coat), (&self.friend, &self.friend_coat)]
            .into_iter()
            .filter(|(animal, _)| !animal.trim().is_empty() && !animal.trim().eq_ignore_ascii_case("none"))
            .map(|(animal, coat)| if coat.trim().is_empty() { animal.trim().to_lowercase() } else { format!("{}:{}", animal.trim().to_lowercase(), coat.trim().to_lowercase()) })
            .collect()
    }
}

/// One entry of `[pet] pets` as its animal and coat (empty: the animal's own).
pub fn pet_entry(entry: &str) -> (String, String) {
    let (animal, coat) = entry.split_once(':').unwrap_or((entry, ""));
    (animal.trim().to_lowercase(), coat.trim().to_lowercase())
}

/// When the screen locks by itself.
#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct LockSettings {
    /// Minutes without input before it locks, plugged in; 0 never does. "Stay awake" holds it off.
    pub idle: u32,
    /// The same on battery.
    pub idle_battery: u32,
    /// Lock before the machine sleeps (closing the lid, suspend from anywhere).
    pub before_sleep: bool,
    /// Unlock with a fingerprint too, when fprintd has a reader and your fingers.
    pub fingerprint: bool,
}

impl Default for LockSettings {
    fn default() -> Self {
        Self { idle: 10, idle_battery: 5, before_sleep: true, fingerprint: true }
    }
}

/// What happens while you're away (besides locking, which is `[lock]`'s), and what the lid and
/// the power button do. Minutes without input; 0 leaves a step out. Apps that keep the screen
/// on (a video playing) and "Stay awake" hold every step off.
#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct PowerSettings {
    /// Plugged in: dim the screens, turn them off, put the machine to sleep.
    pub dim: u32,
    pub off: u32,
    pub suspend: u32,
    /// The same on battery.
    pub dim_battery: u32,
    pub off_battery: u32,
    pub suspend_battery: u32,
    /// Dimmed, a screen keeps this share of its brightness (a screen with no backlight gets a
    /// dark veil about as dark).
    pub dim_level: u32,
    /// Once locked, the screens go off after this many minutes without input; 0 waits for `off`.
    pub off_locked: u32,
    /// Closing the lid on battery, plugged in ("same": as on battery), and with another screen:
    /// "system" (as logind is set), "suspend", "hibernate", "lock", "nothing".
    pub lid: String,
    pub lid_plugged: String,
    pub lid_docked: String,
    /// The power button: "system", "menu" (the session menu), "suspend", "hibernate",
    /// "poweroff", "lock", "nothing". Anything but "system" needs the key bound to
    /// `asterism msg power button` in the compositor.
    pub button: String,
}

impl Default for PowerSettings {
    fn default() -> Self {
        Self {
            dim: 5,
            off: 15,
            suspend: 30,
            dim_battery: 2,
            off_battery: 7,
            suspend_battery: 15,
            dim_level: 30,
            off_locked: 1,
            lid: "system".into(),
            lid_plugged: "same".into(),
            lid_docked: "system".into(),
            button: "system".into(),
        }
    }
}

/// Warmer colours in the evening.
#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct NightLightSettings {
    /// "off", "on", or "schedule" (from `start` to `end`).
    pub mode: String,
    /// How warm at night, in kelvin (6500 is the screen as it is; 4000 is cosy, 3000 very warm).
    pub temperature: u32,
    /// "HH:MM", or "sunset" / "sunrise" from the weather's place.
    pub start: String,
    pub end: String,
}

impl Default for NightLightSettings {
    fn default() -> Self {
        Self { mode: "off".into(), temperature: 4000, start: "sunset".into(), end: "sunrise".into() }
    }
}

/// The focus timer's rhythm, in minutes.
#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct TimerSettings {
    pub focus: u32,
    pub short_break: u32,
    pub long_break: u32,
    /// A long break after this many rounds of focus.
    pub rounds: u32,
}

impl Default for TimerSettings {
    fn default() -> Self {
        Self { focus: 25, short_break: 5, long_break: 15, rounds: 4 }
    }
}

impl TimerSettings {
    pub fn focus_settings(&self) -> crate::timers::FocusSettings {
        let m = |v: u32| crate::timers::mins(v.clamp(1, 600) as u64);
        crate::timers::FocusSettings { work: m(self.focus), short_break: m(self.short_break), long_break: m(self.long_break), rounds: self.rounds.max(1) }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct LauncherSettings {
    /// For apps that run in a terminal; empty finds one ($TERMINAL, kitty, foot, alacritty…).
    pub terminal: String,
    /// Where `?question` searches; `{}` is replaced by the question.
    pub search: String,
}

impl Default for LauncherSettings {
    fn default() -> Self {
        Self { terminal: String::new(), search: "https://duckduckgo.com/?q={}".into() }
    }
}

/// Colours that override the scheme's, as `#rrggbb` or `#rrggbbaa`.
#[derive(Debug, Clone, Deserialize, Default)]
#[serde(default)]
pub struct Colors {
    pub text: Option<String>,
    pub text_soft: Option<String>,
    pub card: Option<String>,
    pub warn: Option<String>,
    /// The colour the whole scheme grows from; unset takes it from the wallpaper.
    pub accent: Option<String>,
    /// The bar's and the frame's colour.
    pub surface: Option<String>,
    /// Apps that get the scheme too, as files of their own to include: kitty, foot,
    /// alacritty, gtk.
    pub apps: Vec<String>,
    /// The bar's icons: tinted (empty too) leans toward the wallpaper's colour, accent is that
    /// colour, colourful gives each group of icons a colour of its own, plain is the text's.
    /// (Not `icons`: that's the icon set, at the top of the config.)
    pub bar_icons: String,
    /// The desktop's widgets: tinted takes the wallpaper's colour, plain doesn't.
    pub widgets: String,
    /// The scheme: "dark" (empty too), "light", or "auto" (light from `light_from` to
    /// `dark_from`).
    pub mode: String,
    /// When "auto" turns light and dark: "HH:MM", or "sunrise" / "sunset" from the weather's
    /// place (empty: those two).
    pub light_from: String,
    pub dark_from: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct Config {
    /// The world the bar's light comes from: aster, nere, ocre or vesper.
    pub planet: String,
    pub style: BarStyle,
    pub size: BarSize,
    pub position: Position,
    pub page_style: PageStyle,
    /// How many workspaces the bar shows at least on niri (it keeps only those in use), and
    /// how many pages one group shows on Hyprland.
    pub pages: u32,
    pub clock: Clock,
    /// Numbers beside the volume, the battery and the resources.
    pub percent: bool,
    pub media_title: MediaTitle,
    /// Background apps drawn in the bar's own colour.
    pub tray_tint: bool,
    /// The bar's top-right corner opens the control centre.
    pub hot_corner: bool,
    /// The bar goes out of sight and leaves its room to windows, and comes back when the
    /// pointer touches its edge of the screen (not with the `frame` style, whose edge it is).
    pub autohide: bool,
    /// A card with the cover and the title when the song changes.
    pub song_popup: bool,
    /// Be the polkit authentication agent (asks your password when an app needs it).
    pub polkit_agent: bool,
    /// How strongly text glows off the wallpaper, 0 to 1 (0: none, the clean look).
    pub glow: f32,
    /// The frame around the screen, in pixels (0 for none), with the `frame` style.
    pub frame: u32,
    /// How round the frame's inner corners are.
    pub frame_radius: u32,
    /// How round the corners of menus, panels, pop-ups and what's in them are: "rounded" (the
    /// usual), "small" or "square".
    pub corners: String,
    /// The font family; "Google Sans Flex" and "Poppins" ship with the shell.
    pub font: String,
    /// The shell's language: "auto" (the locale's, from $LANG), "en" or "fr" (`crate::i18n`).
    pub language: String,
    /// The icon pack: "outline" (Material Symbols, outlined), "material" (filled) or "phosphor".
    pub icons: String,
    /// Only put a bar on these outputs (empty: every output).
    pub outputs: Vec<String>,
    pub layout: Layout,
    /// The status items, in order: notifications, keyboard, network, bluetooth, volume,
    /// battery, settings, session.
    pub status: Vec<String>,
    /// The resources: cpu, memory, temperature, network.
    pub resources: Vec<String>,
    /// Leave unset for tools that suit the compositor you're on.
    pub tools: Option<Vec<Tool>>,
    pub commands: Commands,
    pub colors: Colors,
    pub notifications: NotificationSettings,
    pub launcher: LauncherSettings,
    pub timers: TimerSettings,
    pub weather: WeatherSettings,
    pub night_light: NightLightSettings,
    pub lock: LockSettings,
    pub power: PowerSettings,
    pub widgets: WidgetSettings,
    pub wallpaper: WallpaperSettings,
    pub pet: PetSettings,
    pub day: DaySettings,
    pub privacy: PrivacySettings,
    pub phone: PhoneSettings,
    pub dock: DockSettings,
    pub blur: BlurSettings,
    pub sky: SkySettings,
    /// Your own bar items, by name: put `custom/NAME` in `[layout]` to show one.
    pub modules: std::collections::BTreeMap<String, crate::scripts::ScriptModule>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            planet: "vesper".into(),
            style: BarStyle::Line,
            size: BarSize::Normal,
            position: Position::Top,
            page_style: PageStyle::Dots,
            pages: 8,
            clock: Clock::default(),
            percent: true,
            media_title: MediaTitle::Scroll,
            tray_tint: false,
            hot_corner: true,
            autohide: false,
            song_popup: true,
            polkit_agent: true,
            glow: 0.0,
            frame: 8,
            frame_radius: 22,
            corners: "rounded".into(),
            font: "Google Sans Flex".into(),
            language: "auto".into(),
            icons: "outline".into(),
            outputs: Vec::new(),
            layout: Layout::default(),
            status: ["timer", "notifications", "keyboard", "network", "bluetooth", "volume", "battery", "control", "session"]
                .iter()
                .map(|s| s.to_string())
                .collect(),
            resources: vec!["cpu".into(), "memory".into(), "temperature".into(), "network".into()],
            tools: None,
            commands: Commands::default(),
            colors: Colors::default(),
            notifications: NotificationSettings::default(),
            launcher: LauncherSettings::default(),
            timers: TimerSettings::default(),
            weather: WeatherSettings::default(),
            night_light: NightLightSettings::default(),
            lock: LockSettings::default(),
            power: PowerSettings::default(),
            widgets: WidgetSettings::default(),
            wallpaper: WallpaperSettings::default(),
            pet: PetSettings::default(),
            day: DaySettings::default(),
            privacy: PrivacySettings::default(),
            phone: PhoneSettings::default(),
            dock: DockSettings::default(),
            blur: BlurSettings::default(),
            sky: SkySettings::default(),
            modules: Default::default(),
        }
    }
}

pub fn default_path() -> PathBuf {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| home().join(".config"));
    base.join("asterism").join("config.toml")
}

/// "~/Pictures/sky.jpg" → "/home/you/Pictures/sky.jpg".
pub fn expand_home(path: &str) -> PathBuf {
    match path.strip_prefix("~/") {
        Some(rest) => home().join(rest),
        None => PathBuf::from(path),
    }
}

/// Writes a file whole or not at all: into a new file beside it, then renamed over it, so
/// whatever reads it meanwhile (the config's poll every 2 s) never sees half of it. A link (a
/// dotfiles manager's) is followed, so the file it points at is the one replaced.
pub fn write_whole(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let target = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let name = target.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let temp = target.with_file_name(format!(".{name}.{}.new", std::process::id()));
    let written = (|| {
        let mut file = std::fs::File::create(&temp)?;
        // The old file's permissions, not the umask's
        if let Ok(meta) = std::fs::metadata(&target) {
            file.set_permissions(meta.permissions())?;
        }
        file.write_all(bytes)?;
        file.sync_all()?;
        std::fs::rename(&temp, &target)
    })();
    if written.is_err() {
        let _ = std::fs::remove_file(&temp);
    }
    written
}

pub fn home() -> PathBuf {
    std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("/"))
}

impl Config {
    /// Reads the file; a missing file is the defaults, a broken one is reported and the defaults used.
    /// The config, or the defaults if it can't be read (said in the log).
    pub fn load(path: &Path) -> Self {
        Self::try_load(path).unwrap_or_else(|error| {
            log::error!("{error}");
            Self::finished(Config::default())
        })
    }

    /// The config as the file says it (no file: the defaults), or why it can't be read. A
    /// reload uses this to keep the settings it has while the file is mid-edit.
    pub fn try_load(path: &Path) -> Result<Self, String> {
        let config = match std::fs::read_to_string(path) {
            Ok(text) => toml::from_str::<Config>(&text).map_err(|error| format!("{}: {error}", path.display()))?.sanitized(),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Config::default(),
            Err(error) => return Err(format!("{}: {error}", path.display())),
        };
        Ok(Self::finished(config))
    }

    fn finished(mut config: Self) -> Self {
        // A picture chosen in the wallpaper changer stands in for the config's
        config.wallpaper.configured = config.wallpaper.image.clone();
        crate::wallpapers::apply_chosen(&mut config.wallpaper);
        config
    }

    fn sanitized(mut self) -> Self {
        self.pages = self.pages.clamp(4, 10);
        self.glow = self.glow.clamp(0.0, 1.0);
        self
    }
}

/// The tools that work out of the box where you are, when the config doesn't list its own.
pub fn default_tools(niri: bool) -> Vec<Tool> {
    let mut tools = Vec::new();
    if niri {
        tools.push(Tool { icon: "capture".into(), command: String::new(), label: "Screenshot and recording".into(), kind: "capture".into() });
        tools.push(Tool {
            icon: "picker".into(),
            command: "niri msg pick-color | awk '/Hex/ {print $2}' | wl-copy -n".into(),
            label: "Pick a colour".into(),
            kind: String::new(),
        });
    } else {
        tools.push(Tool { icon: "capture".into(), command: String::new(), label: "Screenshot and recording".into(), kind: "capture".into() });
        tools.push(Tool {
            icon: "picker".into(),
            command: "hyprpicker -a".into(),
            label: "Pick a colour".into(),
            kind: String::new(),
        });
    }
    tools.push(Tool { icon: "clipboard".into(), command: String::new(), label: "Clipboard history".into(), kind: "clipboard".into() });
    tools.push(Tool { icon: "microphone".into(), command: String::new(), label: "Microphone".into(), kind: "microphone".into() });
    tools.push(Tool { icon: "coffee".into(), command: String::new(), label: "Stay awake".into(), kind: "awake".into() });
    tools
}

/// Whether every program a shell command starts with can be found, so a tool that
/// can't work doesn't sit in the bar.
pub fn command_available(command: &str) -> bool {
    let programs = command
        .split(['|', ';', '&'])
        .filter_map(|part| part.split_whitespace().find(|word| !word.contains('=')))
        .filter(|word| !word.starts_with('"') && !word.starts_with('$') && !word.starts_with('('));
    let path = std::env::var_os("PATH").unwrap_or_default();
    let dirs: Vec<PathBuf> = std::env::split_paths(&path).collect();
    programs.into_iter().all(|program| {
        if program.contains('/') {
            return Path::new(program).exists();
        }
        // Shell builtins and helpers every system has
        if matches!(program, "awk" | "sed" | "echo" | "printf" | "test" | "[") {
            return true;
        }
        dirs.iter().any(|dir| dir.join(program).is_file())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_screen_can_have_a_picture_of_its_own() {
        let config: Config = toml::from_str("[wallpaper]\nimage = \"~/main.png\"\n\n[wallpaper.screens]\nHDMI-A-1 = \"~/city.jpg\"\neDP-1 = \"\"\n").unwrap();
        let w = &config.wallpaper;
        assert_eq!(w.for_screen("HDMI-A-1").image, "~/city.jpg");
        assert_eq!(w.for_screen("eDP-1").image, "~/main.png", "an empty entry is no picture of its own");
        assert_eq!(w.for_screen("DP-2").image, "~/main.png");
        assert!(w.main_shows(&["HDMI-A-1".into(), "eDP-1".into()]), "eDP-1's entry is empty");
        assert!(!w.main_shows(&["HDMI-A-1".into()]), "every screen has its own");
        assert!(w.for_screen("HDMI-A-1").screens.is_empty(), "the other screens' pictures don't touch this one's repaint key");
    }

    #[test]
    fn writes_whole_files_through_links() {
        let dir = std::env::temp_dir().join(format!("asterism-write-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("dotfiles")).unwrap();
        let real = dir.join("dotfiles/config.toml");
        std::fs::write(&real, "old").unwrap();
        let link = dir.join("config.toml");
        std::os::unix::fs::symlink(&real, &link).unwrap();
        write_whole(&link, b"new").unwrap();
        // The link stays a link, the file it points at has the new text, nothing is left over
        assert!(std::fs::symlink_metadata(&link).unwrap().file_type().is_symlink());
        assert_eq!(std::fs::read_to_string(&real).unwrap(), "new");
        assert_eq!(std::fs::read_dir(dir.join("dotfiles")).unwrap().count(), 1);
        // A missing file is made
        write_whole(&dir.join("fresh"), b"x").unwrap();
        assert_eq!(std::fs::read(dir.join("fresh")).unwrap(), b"x");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_config_with_a_mistake_is_an_error_not_the_defaults() {
        let dir = std::env::temp_dir().join(format!("asterism-config-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.toml");
        std::fs::write(&path, "style = \"frame\"\n[lock\n").unwrap();
        assert!(Config::try_load(&path).is_err());
        assert!(Config::try_load(&dir.join("none.toml")).is_ok());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
