# AGENTS.md

Guide for anyone (AI agent or human) working on **Asterism** (`asterism`): what it is, how it's built, the
rules it follows, where it stands, and what comes next. Read this before changing code.

## What this project is

Asterism began as a rewrite of the top bar of [ETEA Shell](https://github.com/SDcold/etea-shell)
(a Quickshell/QML desktop shell) as a standalone **pure-Rust** program for **niri** and
**Hyprland**, and is now a **complete desktop shell**, and the user's only one (it replaced
Noctalia on 2026-11-21): bar and menus, launcher, dock, window overview, control centre,
notifications, lock screen (with fingerprint), polkit/Wi-Fi/Bluetooth prompts, wallpaper and
its changer (pictures, and live video/GIF wallpapers), desktop widgets (solid to see-through),
optional frosted-glass blur by the compositor, settings app, dashboard, a day panel (to-do,
notes), clipboard history, screenshots and recording, timers, weather, night light,
keyboard-shortcut sheet, pets (any number; cat, fox, bird, panda, tiger, lion), a privacy pill
(microphone, camera, screen in use). README.md is the user-facing
tour, grouped by what you're doing; this file is how it works and where it stands.

**The look is Asterism's own ("hairline"), chosen 2026-11-20** after the user dropped ETEA's
starry look as too busy and asked for something "neat and minimal", pointing at
cykler01/cykler-caelestia as a *reference only* ("you don't need to copy everything, design it
yourself"). Don't drift back to either ETEA's stars or a straight Caelestia copy. The rules:

- **Colour comes from the wallpaper**: a dark Material 3 tonal-spot scheme (`palette.rs`) grown
  from the image's most telling colour, or `[colors] accent`. Paint with the roles on `Theme`
  (`surface`, `card_deep`, `primary`, `outline_variant`…), never hard-coded colours.
- **Flat surfaces, edged with a hairline** (`Theme::hairline()`, 1 px `outline_variant`): the bar
  is a solid strip with a hairline on its inner edge; menus, panels and toasts are `Prim::Card`s
  (container colour, hairline, a soft 3-layer shadow, radius `t.radius` = 16) floating 8 px off
  the bar. No glow, no stars, no ink lines.
- **Frosted glass is opt-in and the compositor's** (`app/blur.rs`, ext-background-effect): the
  hairline look stays the default. A surface asking for blur draws its cards with
  `Theme::frosted()` (card at 0.7, no shadow) and full-screen dims at `FROSTED` (0.6); widgets
  have their own opacity. Never fake blur in the shell (no blurring of the wallpaper's pixels).
- **One flourish, the asterism**: workspaces are dots; busy ones solid and joined by a thin
  line, empty ones hollow rings, the current one a larger accent dot with a ring.
- **Accent marks state, sparingly**: hover on the bar is a short accent underline that widens
  in (`underline()` in `app/mod.rs`), not a tinted pill; sliders are a 4 px track with a round
  thumb; switches are compact (36×20); tiles are outlined when off, filled `primary_container`
  with an accent icon disc when on; small letter-spaced capital labels (`Col::label`) head groups.
- Type: Google Sans Flex; icons: thin Material outline. Motion stays quick (160 / 260 ms).
- The other styles stay supported: `frame` (screen frame + attached drawers with fillets),
  `floating`, `islands`, `transparent`. Check `line` and `frame` after any visual change.

Licence: GPL-3.0-or-later (same as ETEA). Bundled assets keep their licences: Google Sans Flex
and Poppins (OFL), Material outline icons and Material Symbols (Apache 2.0), Phosphor (MIT).

## Hard constraints (decided with the user, don't undo them)

- **No GTK, no Qt, no gtk-layer-shell.** The user chose pure Rust over installing
  `gtk4-layer-shell`. Wayland is spoken directly through smithay-client-toolkit (and
  `wayland-protocols` with `staging`, for protocols sctk doesn't wrap).
- **The only system library linked is libxkbcommon** (via sctk's `xkbcommon` feature, for typing
  in the launcher with real layouts). It's present on every Wayland desktop. Don't add other C
  libraries (no libpulse, no libpam bindings, no image libraries with C code) without asking.
- **Spawning standard CLI tools is fine** where a protocol is impractical: `pactl` for sound,
  `curl` for web album art, `nmcli` to join wifi, `systemd-run` to start apps, `wl-copy`,
  `gio` to open and empty the trash (with a plain-file fallback), `ffmpeg` to decode video
  wallpapers (GIFs are decoded in Rust, by the `gif` crate).
- **zbus is pinned to 5.x** on purpose (6.x reorganised its API). Don't bump it casually.
- Must work on **both niri and Hyprland**. Hyprland 0.55+ uses a Lua config where `dispatch`
  takes Lua (`hl.dsp.focus({ workspace = 3 })`); older versions take `workspace 3`. The Hyprland
  backend tries one form and falls back to the other, remembering which worked. Keep that.
- **Never put a second visible bar on the user's desktop to "check" a visual change** when a
  snapshot will do (see Verifying).

### The user's machine (since 2026-11-21)

Asterism **is** the user's shell now: niri starts `/home/uncore/.local/bin/asterism`
(`spawn-at-startup`; Noctalia's line is commented out; the original config is saved as
`~/.config/niri/config.kdl.before-asterism`). The bar's middle is `["resources", "clock", "day", "weather", "media"]` (`day` added
2026-11-23). Binds (all `asterism msg …`): Mod+Space launcher,
Mod+A control centre, Mod+Shift+D day panel, Mod+D dock, Mod+N notifications, Mod+W wallpaper changer, Mod+Shift+W random
wallpaper, Mod+Shift+Escape session menu, Mod+Alt+L lock, Mod+Ctrl+V clipboard,
Mod+Shift+Slash shortcuts sheet, Mod+O overview; volume/brightness/media keys stay on
wpctl/brightnessctl/playerctl. The lock is Asterism's own (`[lock] idle = 10`, `before_sleep =
true`). After a rebuild, `install -Dm755 target/release/asterism ~/.local/bin/asterism`, then
restart it (`pkill -x asterism; setsid -f ~/.local/bin/asterism`) for the change to show.

The machine: laptop, eDP-1 1920×1200 at scale 1, and (seen since 2026-11-22) a second
monitor, an MSI MP251W on HDMI-A-1, 1920×1080 at scale 1: so two bars, two wallpapers and two
desks, and a video wallpaper runs two players (two `ffmpeg`). niri 26.04 with `default-column-width 0.9` and
`prefer-no-csd` (so windows open wide and nobody draws title bars). PipeWire with
pipewire-pulse (`parec`, `pactl`, `pw-record` present). kitty (its kitty.conf still includes
`themes/noctalia.conf`; pointing it at `asterism-colors.conf` was offered, not done) and GTK
through adw-gtk3-dark (gtk.css is a symlink to the theme). The user's config has
`[wallpaper] interval = 5` (asked for 2026-11-21) with the default random animation, `fit =
"stretch"`, `live = true` and `live_battery = true` (set by the user in Settings on 2026-11-22;
their folder has one GIF, street2.gif, so the rotation can land on it); widgets: only the
visualizer (so nothing shows unless music plays); pets: none since 2026-11-24 (`pets = []`;
five birds before), `size = 70`, no bed, `sounds = false`. The bar (as of 2026-11-24):
`style = "transparent"` (so the bar's ink follows the wallpaper under each item),
`page_style = "kanji"`, `pages = 8`, `[colors] bar_icons = "colourful"`. Wallpapers: folder
`~/Pictures/Wallpapers` (234 pictures, one GIF; they also keep videos in `~/Videos`, e.g. a
1080p and a 4K h264, and switched to it once), `live_scale = 100` (set by the user after the
default went to 75), the picture on screen often street2.gif or a video. The HDMI monitor
isn't always plugged in (eDP-1 alone on 2026-11-24). `[blur]`: dock, launcher,
overview, wallpapers, control and notifications all on; widget blur off. One VPN saved in NetworkManager
("client"); BlueZ off; no slurp/grim/tesseract. The dock (since 2026-11-22), set by the user in
Settings: `pinned = ["kitty", "com.microsoft.VSCode"]`, `magnify = false`, `corners =
"small"`, `background = "glass"`, `attached = true` (on the bottom edge, hiding). Measured on
their screen after the second optimization round (2026-11-23, five birds out): 27.3 MB RSS
(19.1 MB of it the binary and fonts, file-backed; 6.2 anon; 2.1 shm), 2.2 % CPU.

How the user works: short requests, picks from offered options; after each round they want
the build installed and the shell restarted. **Ask before restarting** (they've said yes every
time): it briefly takes the bar away and empties the clipboard history, which lives in memory.
They try things by hand afterwards, so end with what needs their pointer or keys. They commit
themselves (the latest: 9bf9d80, the bar's arrangement); commit only when asked. When they
send a screenshot of something still wrong, reproduce it with their own wallpaper and state
at scale 1 before fixing (two fixes on 2026-11-24 looked right only in a 4× or made-up shot). The project's rename
history (etea-bar) was removed on request; keep the ETEA Shell credit in the README.

## Build, run, test

```sh
cargo build --release
./target/release/asterism                       # run the shell (refuses if one already runs)
./target/release/asterism msg help              # drive the running shell
cargo test --release                            # 130 tests (+3 opt-in, --ignored), see below
ASTERISM_WRITE_LOGO=1 cargo test --release logo # rewrite assets/logo/asterism.svg from src/logo.rs
ASTERISM_SOUNDS=dir cargo test --release write_samples -- --ignored   # the pet's sounds as WAVs
cargo test --release pet::tests::frame_cost -- --ignored --nocapture  # what a pet frame costs
cargo test --release frame_cost -- --ignored --nocapture   # a wallpaper animation frame's cost
cargo clippy --release                          # remaining warnings are style-only
cargo run --example fixtures -- 60              # fake MPRIS player + fake tray app, 60 s
RUST_LOG=asterism::app=trace asterism           # per-frame timings
```

Rust edition 2024 (let-chains are used everywhere). Config lives at
`~/.config/asterism/config.toml` (see `config.example.toml`), polled every 2 s and hot-reloaded.

## Verifying changes

The snapshot mode renders with **live data and no compositor** into a PNG. Use it for every
visual change and look at the result:

```sh
asterism --snapshot out.png [--width 1920] [--scale 2] [--hover KEY] [--wait 3]
asterism --snapshot out.png --menu NAME [--focus KEY] [--room PX --scroll PX]
asterism --snapshot out.png --panel launcher|toasts|osd|control|auth|wallpaper [--query TEXT]
asterism --snapshot out.png --panel wallpapers [--query moving|pictures|find:WORDS]   # the picker
asterism --snapshot out.png --panel day [--query typing|notes]            # the day panel (reads [day] folder)
asterism --snapshot out.png --panel wallpaper --menu NAME|control|day   # whole desktop, menu in place
asterism --snapshot out.png --panel widgets [--hover widget.KIND]  # the desktop while arranging widgets
asterism --snapshot out.png --panel deskmenu [--query KIND]        # the desktop's right-click menu
asterism --snapshot out.png --panel song                           # the new-song card (needs a player)
asterism --snapshot out.png --panel dock [--query sample,APP|apps|trash,drag,left|top|right] --demo  # the dock, out
asterism --snapshot out.png --panel deskmenu --query dock:APP|dock:@trash|dock:@trash!  # its menus
asterism --snapshot out.png --panel transition [--query KIND@0.3]  # a frame of the wallpaper changing
asterism --snapshot out.png --panel pet --query cat[:coat]|fox|bird --scale 2  # every pose
asterism --snapshot out.png --panel settings --query PAGE|bar:ITEM|pets:N|search:WORDS[@PX]  # @PX: scrolled
asterism --snapshot out.png --demo      # made-up workspaces, windows, networks (use for anything shared)
```

`--panel wallpaper --menu …` is the truest picture: the bar, the frame (if any) and the open
menu or control centre where they'd really sit. Plain `--panel control` shows the card alone.

Menu names: calendar, media, sound, network, bluetooth, power, session, machine, traffic,
keyboard, notifications, privacy, tray (first tray item). `--menu privacy` and `--hover
status.privacy` inject sample use (`privacy::sample`) when nothing is really in use. Piece keys for `--hover`/`--focus` look like
`clock`, `page.1`, `status.volume`, `media.pause`, `tray.entry.3`. Snapshots inject sample
notifications when none exist. Run `examples/fixtures` first to get media and tray content.

For behaviour that needs a compositor, prefer short scripted runs (`timeout 8 asterism`), the
control socket (`asterism msg …`), and `niri msg layers` (and `niri msg windows`, for the settings window) to see which surfaces mapped. To test
the notification daemon without fighting the user's daemon, use a private bus:
`dbus-run-session -- sh script.sh` with `notify-send` inside.

**Nested niri, for anything that would disturb the real session** (the lock screen, idle,
clipboard): run `niri -c min.kdl` (a config with nothing but `hotkey-overlay { skip-at-startup }`)
from the real session: it opens as a window with its own Wayland display (`wayland-2`) and its
own clipboard. Run a throwaway shell in it with `WAYLAND_DISPLAY=wayland-2 asterism -c
test.toml` (polkit off, notification daemon off, `[lock] before_sleep = false`) and drive it with
`WAYLAND_DISPLAY=wayland-2 asterism msg …` (the control socket is per display). Stop it by its
config path (`pkill -f -- "-c …/test.toml"`), **never** `pkill -x asterism` while testing. To see
it, prefer asking the nested niri itself (`NIRI_SOCKET=<nested socket> niri msg action
screenshot-screen --write-to-disk true`): it copies to the nested clipboard, not the user's. A
screenshot from the real session (`niri msg action screenshot-window --id N`) also lands on the
user's clipboard, and must come **only after checking the id is the nested `niri` window**: an
empty id screenshots whatever is focused (it happened once and caught one of the user's own
windows; the file was deleted). Move or delete such screenshots from ~/Pictures/Screenshots
afterwards (they're named by the time; check the newest is yours).

**A pretend pointer in nested niri** (`examples/pointer.rs`, wlr-virtual-pointer): `WAYLAND_DISPLAY=wayland-2
target/release/examples/pointer flip move X Y wait MS glide X Y MS nudge DX DY click rclick press release`.
Run it only against the nested niri (it moves the pointer of whatever display it's given). Its
winit output is flipped vertically (`niri msg outputs`, Transform), hence `flip`; with it the
last row is y = height − 2 (1146 on a 1148-high output). Keep one sequence in **one run**: each
run is a new pointer device, and niri moves focus about when the last one goes. While the
nested window is off screen, niri hands input to clients about once a second, in batches, so
the shell's log shows the order of events, not their timing. Key presses and grabs still need
the user.

Things a script can't do (key presses, grabs, how it feels) must be listed for the user to try.

**README screenshots** (`screenshots/readme/`, all 29 remade 2026-11-24, with dock.png,
privacy.png, pet-panda/tiger/lion.png new; the README is public, so nothing of the user's may
show). How they were made, to redo after visual changes:

- Wallpapers: original abstract gradients, never the user's (their folder is mostly third-party
  art). They aren't kept in the repo: remake them (2026-11-24's had Shepards points per colour,
  e.g. dusk `0,0 #0f0f24 960,0 #241638 480,300 #1d1533 0,600 #2a1a3a 960,600 #4a2236` with a
  `#d08070` stroke along `bezier 0,420 320,300 640,480 960,330`), plus a made-up `drift.gif` (8
  frames of a gradient whose stroke shifts by ±60 px, 640×400, `-delay 14`) so the picker shows
  a GIF badge and Moving 1. Each one `magick -size 960x600 xc: -sparse-color Shepards "<5 dark points>" -blur 0x40`,
  screened with a blurred bezier stroke of a lighter colour at 55 % (`-strokewidth 70 … -blur
  0x45`), resized to 1920×1200: dusk, lagoon, bloom, amber, night, moss.
- A scratch config: those pictures as `image`/`directory`, `grain = 0.0`, `[weather] city =
  "Lisbon"` (the default would show the user's city; the old widgets.png did), `lyrics = false`,
  `[day] folder = ""`. `XDG_STATE_HOME` scratch, with a hand-written `widgets.json` per layout
  (places are screen fractions `[x, y]`).
- `XDG_CACHE_HOME` scratch too (the picker's thumbnails go to the cache). And a scratch
  `XDG_DATA_DIRS` holding copies of a dozen common apps' desktop files (firefox, kitty, Nautilus,
  mpv, LibreOffice ×3, Chrome, nvim, btop, pavucontrol, imv, VS Code, plus `code.desktop` and
  `spotify.desktop` for the demo's windows) with `icons`/`pixmaps` linked to /usr/share's: the
  2026-11-21 launcher shot showed the user's own installed apps. `XDG_CONFIG_HOME` scratch with
  niri's `/usr/share/doc/niri/default-config.kdl` plus Asterism's binds from the README, for the
  shortcuts sheet (it read the user's real binds before).
- Widgets: `$XDG_STATE_HOME/asterism/widgets.json` = clock 0.05,0.10 · weather 0.05,0.36 ·
  media 0.05,0.58 · visualizer 0.05,0.78 · note 0.42,0.64 · calendar 0.78,0.10 · system
  0.78,0.56 (the defaults put the note on the clock).
- The shots, at 1440 wide with `--demo`: hero (`--panel wallpaper --menu control`, widgets
  clock/weather/media), colours (the same over lagoon/amber/bloom/night, 720×450 each, 2×2,
  16 px apart), bars (`--panel wallpaper` per style, the top 1440×72, 8 px apart), frame
  (`--menu calendar`), day, launcher, overview, dashboard, shortcuts, desktop, arrange
  (`--panel widgets --hover widget.media`), settings (1200 wide, `--query 0`), clipboard (crop
  700×420+368+96), transitions (`--query ink|circle|blinds@0.45` at 720, montage +6+6),
  menus-1 (media, sound, network, weather) and menus-2 (calendar, timer, notifications, power)
  and cards (toasts, song, peek `--query 4`, deskmenu): `--menu`/`--panel` alone, tops aligned
  12 px apart on `#0f0e13`; dialogs (auth, wifi, pair: crops 560×400+440+150 of 1440×700);
  osd as is; privacy (`--panel wallpaper --menu privacy`, crop 650×440+790+0); dock (`--panel
  dock --query sample,asterism-settings --scale 2`); pets (`--panel pet --query ANIMAL --scale 2`).
- Workspaces strip (`workspaces.png`, 1476×132): `--panel wallpaper --width 1440 --scale 2
  --demo` per `page_style`, each cropped `460x132+0+0`, laid at x 24 / 508 / 992 on `#0f0e13`.
- Everything inside `dbus-run-session` with `examples/fixtures` started there, so the fake
  player and tray never reach the user's session. `--demo` on every shot that shows the
  compositor, networks, processes or the to-do list (it fakes workspaces, windows, Wi-Fi and
  VPN names, the network list capped at six, processes, `day::sample()`). The polkit card shows
  `$USER`: run it with `USER=alex`. The wallpaper picker shows its folder: run it with
  `HOME=<scratch>` and the pictures under `~/Pictures/Wallpapers`.
- Width 1440 (16:10). Composites with `magick montage … -depth 8` (montage writes 16-bit PNGs
  otherwise, 2+ MB each); everything `-strip -define png:compression-level=9`: 3.5 MB in all.
- `--panel wallpaper --menu day` draws the day panel in place (added for this), like `control`.
- A downscaled contact sheet can show false banding on these gradients; check a full-size crop.
- The older top-level `screenshots/*.png` are not referenced by the README.

**Pitfalls met while testing on the user's machine** (each cost a wrong result or a side effect
once):

- A nested test shell inherits `NIRI_SOCKET` from the real session, so it reads (and could act
  on) the user's real windows: its overview and dock showed them. Set `NIRI_SOCKET` to the
  nested niri's socket (`/run/user/1000/niri.wayland-2.*.sock`) for the test shell.
- Snapshots can't show blur: the compositor does it. Check it in nested niri with a
  `screenshot-screen` there, over a busy wallpaper (the fractal test video showed it best; a
  dark one hides it), and compare with it off.
- Killed with SIGTERM, a test shell leaves `$XDG_RUNTIME_DIR/asterism-wayland-2.sock`
  behind; remove it after.

- The nested niri window is often off screen in the user's scrolling layout, and niri sends no
  frame callbacks to what it doesn't show: animations there get 3–4 frames. Measure the cost of
  a frame instead (`frame_cost`), and don't move the user's focus to make it visible.
- `examples/fixtures` is on the shared session bus, so the user's real shell reacts to it too
  (a second `parec`, a song card). Stop it with `pkill -x fixtures`.
- Never `pkill -f PATTERN` when the pattern is also in your own command line: it killed the
  command's own shell once. Stop a test shell by its config path, as above.
- Snapshots read the user's real `~/.local/state/asterism` (widget places, the chosen
  wallpaper, which wins over `image`). Run them with `XDG_STATE_HOME=<scratch dir>` to start
  clean.
- `cargo test` and `cargo clippy` don't rebuild `target/release/asterism`: `cargo build
  --release` before a snapshot of a change.
- Test configs written by script: multi-line TOML strings need `"""…"""`; check the file
  parses (an invalid config silently falls back to the defaults).
- Top-level `icons` is the icon set; `[colors] bar_icons` is their colour. A blanket
  `sed 's/^icons = …/'` changes both.
- A screenshot (`screenshot-screen`) of an off-screen nested niri is drawn apart from the
  output, so it sends no frame callbacks: it shows whatever was last presented when the window
  was really on screen, not the state now. Trust logs (`RUST_LOG=asterism=debug`) over such
  pictures for anything that changes with time (the pet's pose, an animation).

## Architecture

```
main.rs ── CLI: run | msg … | --snapshot …
   │
   ├── app/ (Wayland thread, calloop event loop)
   │     mod.rs    App: outputs → one bar layer surface each; one xdg popup (the open menu);
   │               pointer/keyboard routing; frame pacing; damage tracking; present()
   │     shell.rs  layer-shell panels: launcher, notification toasts, OSD, control centre;
   │               keyboard routing for panels; `msg` requests
   │     backdrop.rs  wallpaper surfaces (background layer per output), painted on a thread
   │     blur.rs    compositor blur (ext-background-effect) behind widgets and panels
   │     live.rs    live wallpapers as the app runs them: a `crate::live::Player` per backdrop,
   │               asked for a frame when the frame callback has come and nothing holds it
   │               (battery, lock, away: own idle watch); held 60 s → put away; frames copied
   │               into the surface's own pool and scaled by the viewporter
   │     wallpaper.rs the changer as the app runs it: picker panel and its keys (typing searches),
   │               set/step, folders (set, the portal's dialog), palette off-thread, rotation
   │     clipboard.rs ext-data-control: read selections on a worker thread, offer one back
   │     night.rs   wlr-gamma-control per output, schedule, the control-centre switch
   │     idle.rs    one ext-idle-notify watch per power step (dim, lock, off, off-when-locked,
   │               sleep: `power::steps`), Idled/Resumed → do/undo; start_lock() spawns `asterism lock`
   │     power.rs   the dim (backlight via the brightness service + `Veil`s, 1-px Overlay layers, over
   │               screens with no backlight), screens off/on, the lid and the power button
   │     timer.rs   timer actions and the once-a-second tick
   │     fade.rs    closed panels fade out: the last frame kept on the surface (no input, no keys)
   │               and blended down to clear over `t.fast`, then dropped (`fade_out`, `step_fades`)
   │     catcher.rs a menu opened by a keybind (no grab): a clear Top layer over its screen with
   │               holes for the bar's band and the menu; a press on it closes the menu
   │     day.rs     the day panel: open/close (a card centred under the bar), its keys
   │               (task field, notes), tick/remove/clear, a save 1 s after the last change
   │     pet.rs     the pets (`Vec<PetSurface>`, slot = place in `[pet] pets`, no limit): 240×180 Overlay surfaces moved by
   │               margins, one timer but a clock per pet (and one for the props), each picture cut to
   │               what it covers (`pet::tighten`); idle watch, drag, sounds; props (bowl, ball, yarn, bed) on Top
   │     peek.rs    the workspace card under a hovered page dot
   │     dock.rs    the dock's surface: Top layer on its edge (PanelKind::Dock), out/in
│               by a `Sensor` (a 2-px Top layer the whole length of its edge, a 1-px clear buffer
│               stretched), press → click or carry, its menu via the desk menu
   │     autohide.rs the bar out of sight (`autohide`): `revealed` per bar, a 2-px strip input
   │               region while in, zone 0 (`bar_zone`), panels off its place (`bar_overlap`)
│     desk.rs    desktop widgets: per output a `Desk` of small `Part`s, one Layer::Bottom
   │               surface per widget placed by margins (laid out on the whole output, then each
   │               group of pieces shifted into its part); arranging: a 1-pixel dim stretched by
   │               the viewporter, parts remade on Overlay above it; drag to move; starts and
   │               stops the visualizer's capture (`watch_spectrum`)
   │
   ├── services/ (own thread, tokio current_thread runtime; polkit agent, notification daemon…)
   │     send Update → calloop channel → App::update ; receive Command ← App
   │
   ├── bar.rs, popups.rs, cards.rs, launcher.rs   build Pieces from the Model
   ├── ui.rs        Piece, Prim, Action, Animator/Ease
   ├── render/      Painter (tiny-skia): prims, cards, drawers/fillets, icons, per-piece cache; text.rs
   ├── model.rs     Model, Update, Command, Request
   ├── palette.rs   Material 3 scheme from the wallpaper (material-colors: Celebi quantizer + Score)
   ├── wallpapers.rs  the changer: folder listing, remembered choice and recent folders, cached
   │               thumbnails, the picker (search, kinds, folder list, grid, options along the foot)
   ├── lock.rs      the lock screen: its OWN process (`asterism lock`), ext-session-lock, unix_chkpwd
   ├── clipboard.rs history (memory only) + picker; app/clipboard.rs does ext-data-control
   ├── dock.rs      the dock, pure: items (pinned + open apps matched to desktop files), slots,
│               layout, `hole` for carrying, `build` (slide, magnify, dots, names), the trash
├── day.rs       the day panel's files: todo.md (Markdown checklist) + notes.md, parse/write/load/save
   ├── logo.rs      the mark (Cassiopeia's W, the brightest star ringed): one geometry, drawn as an
   │               icon in the theme's colours (the Settings window's, `SETTINGS_APP`) and as the SVG
   ├── power.rs     pure: which idle steps and waits (AC/battery), what the lid/button do (`Act`,
   │               logind's words), whether the shell holds them, which output is backlit
   ├── privacy.rs   the privacy pill's words: `InUse::of(model, settings)`, readable app names, casts
   ├── shortcuts.rs niri/Hyprland bind parsing + the sheet; timers.rs, weather.rs, night.rs: pure logic
   ├── dashboard.rs graphs (Prim::Area), disks, process list; the machine service samples processes
   │               only while it's open (Command::WatchProcesses)
   ├── widgets.rs   desktop widgets + saved places (~/.local/state/asterism/widgets.json) + lyrics parsing;
   │               `arrange` (placing, shared with snapshots), `placeholder`, `editor` (frames, ×, add strip)
   ├── spectrum.rs  the visualizer's analysis: radix-2 FFT, log bands, auto-gain, fall-off
   ├── pet/         the pets: mod.rs behaviour (friends, bed, `after`, stepped frame clock) (needs, acts, `Pet::step` → events, poses),
   │               draw.rs (rig, IK legs, coats), sound.rs (voices synthesized → WAV)
   ├── live.rs      live wallpapers, pure + threads: `Spec` (what plays), `Player` (a thread per
   │               wallpaper: a frame per ask, paced; `ffmpeg` child for videos, the `gif` crate
   │               for GIFs, composed here), stills (`video_still`, `gif_still`; `images::still`)
   ├── transition.rs wallpaper animations: kinds, `pick` (random, never twice), per-pixel reveal
   │               maps, `compose` (a lookup table per frame), `ease`
   ├── appcolors.rs the scheme for kitty/foot/alacritty/GTK: 16 ANSI colours harmonized to the
   │               source, files beside the apps' configs, written only when changed
   ├── settings.rs  pages of rows → Action::SetSetting(keys, Value) → toml_edit write keeping comments;
   │               drawn as a window (sidebar, page title, titled groups each on a card (`Control::Section`),
   │               galleries of pictures (`Control::Gallery`, the Pets page), stacked when narrow, scrolls)
   ├── world.rs     the wallpaper: an image, a quiet gradient in the scheme, or (opt-in) a planet's hills
   ├── theme.rs     roles from the palette; a bare bar's `light_ink` theme and `Ground` (how light
   │               the wallpaper is along the bar, per slice) for its ink item by item
   ├── config.rs, images.rs, ipc.rs, snapshot.rs
```

### The UI model (read this before touching drawing)

- Everything is rebuilt immediate-mode from the `Model` whenever something changes, as a list
  of **`Piece`s**: small units (a page, the clock, one status icon, a menu row) made of drawing
  **`Prim`s** (Text, Marquee, Icon, GlowIcon, Image, Ring, Line, Rect, Card, Fillet, Drawer).
- A piece carries its **actions** (left/right/middle/scroll up/down/drag), an optional hover
  **label**, `lift` (bar: accent underline on hover), `highlight` (rows: tonal state layer),
  `blocks` (catches clicks with no action), `pad` (room drawn outside the piece: shadows,
  rings), `glow` (legacy, 0 by default), `moving` (needs frames).
- `Painter::piece` renders each piece once into its own pixmap (with glow) and caches it by a
  content hash; frames are composites of those pixmaps.
- **Damage tracking** (`render_bar`, `render_panel`): each frame compares pieces' hash, bounds,
  lift and opacity with the last frame and repaints only the changed rectangle when it is small.
  `present()` keeps up to 3 shm buffers, each with its accumulated stale region, so only damage
  is converted to BGRA and sent. Menus (`render_popup`) repaint fully (they're small).
- Anything drawn that isn't captured by a piece's content hash (theme colours, glow) needs
  `surf.last = None` to force a full repaint (see `App::reload`).
- **Animation**: `Animator::value(key, target, ms, ease)` is immediate-mode: ask every frame,
  it glides. `surf.anim.begin()` must run before a frame's first `value` call and `end()` after
  (snapshot code calls `Surf::begin_frame`). While anything moves, frame callbacks keep coming;
  the media marquee instead uses a 33 ms timer and a pre-rendered glowing strip (cheap).
- Layout units are logical pixels; drawing multiplies by the surface scale (fractional scale via
  wp_fractional_scale + wp_viewporter, else integer buffer scale).
- Menus are xdg popups under the bar. Clicked open: pointer grab, bar layer keyboard
  `OnDemand` while open. Opened by `msg` (no serial): no grab, bar layer keyboard `Exclusive`
  (Esc or the same keybind closes), and the catcher (`app/catcher.rs`) for clicks beside it.
  Back to `None` on close.
- Panels (`app/shell.rs`, `PanelKind`) are layer surfaces (`Role::Layer`), except the settings
  app, an xdg toplevel (`Role::Window`, `open_window`, app id `asterism-settings`, min 720×480,
  decorations asked of the server: niri and Hyprland draw none, so it has its own title area
  that calls `move_` and a ×). Keys reach it only while it has keyboard focus
  (`App::keyboard_on`, from `KeyboardHandler::enter`). Its configure may leave the size to us
  (then `Panel::want`). Launcher = full-output Overlay layer, Exclusive
  keyboard, dimmed backdrop drawn as the patch background, click on backdrop closes; toasts =
  Top layer anchored to the corner, resized via `set_size` + wait for configure; OSD = Overlay,
  empty input region, closed by a generation-checked timer; control centre = full-output Top
  layer (exclusive zone 0, so it sits below the bar), Exclusive keyboard, card at the right
  edge, a click beside the card closes it. Cards that must not close their panel on click set
  `blocks`.
- Slider drags live on `App::drag` (`DragOn::Popup` or `DragOn::Control`); the value under the
  pointer is shown through `popups::State::dragging` until the system reports back. Second-click
  arming (`Action::Arm`) goes to the open menu's state, else the control centre's
  (`App::control_state`).
- Wallpapers (`app/backdrop.rs`): one Background layer per output, painted by `world::render`
  on a spawned thread, sent back through a calloop channel, presented once, then the canvas is
  dropped. `world::key` (size, scale, planet, settings, image mtime) decides repaints.

### Services (`src/services/`)

| Service | Source | Notes |
|---|---|---|
| `niri.rs` | `$NIRI_SOCKET` event stream + one connection per action | tests cover event parsing |
| `hyprland.rs` | `.socket.sock` (open/close per request) + `.socket2.sock` events | Lua/plain dispatch fallback, tests with fake sockets |
| `machine.rs` | /proc/stat, meminfo, net/dev, thermal/hwmon | every 2 s |
| `audio.rs` | `pactl subscribe` + `pactl -f json …` | volume, sinks, mic, per-app streams |
| `mpris.rs` | D-Bus MPRIS | player choice: chosen > playing > remembered > paused > first; art via curl cache |
| `tray.rs` | StatusNotifierWatcher (own it, or join another as host) + DBusMenu | |
| `power.rs` | UPower DisplayDevice + power-profiles-daemon | |
| `network.rs` | NetworkManager (root path signals + 10 s poll) | AP list only while the menu wants it |
| `bluetooth.rs` | BlueZ object manager | |
| `brightness.rs` | /sys/class/backlight; set via logind `SetBrightness` | brightnessctl fallback |
| `login.rs` | logind: Lock and PrepareForSleep (lock first, a "delay" inhibitor); Suspend/Hibernate/PowerOff; "block" inhibitors on handle-lid-switch / handle-power-key while `[power]` gives them an action; UPower's `LidIsClosed` → `Update::Lid`; `Update::SystemPower` (HandleLidSwitch… and CanHibernate) | only in the real shell (`roles.lock`) |
| `polkit.rs` | org.freedesktop.PolicyKit1 agent; password checked by `polkit-agent-helper-1` via `/run/polkit/agent-helper.socket` (polkit ≥ 126) or the setuid helper | registers for the session (XDG_SESSION_ID, else logind's display session); queue of requests; retries on failure |
| `notifications.rs` | org.freedesktop.Notifications daemon, else swaync-client | yields if another daemon owns the name |
| `xkb.rs` | evdev.lst | layout names ↔ codes |
| `portal.rs` | xdg-desktop-portal FileChooser (session bus) | `Command::ChooseFolder` → the desktop's folder dialog → `Update::FolderChosen` |
| `privacy.rs` | inotify on each `/dev/video*` (+ `/dev` for new ones), then `/proc/*/fd` for holders; `pw-dump` (`Graph`) | `Update::Camera`; PipeWire holding a camera → its graph's readers; `graph()`/`process_name` also name niri's and Hyprland's casts |
| (mod.rs) | `LoadApps` → `Update::Apps` (desktop files, for the dock); `CountTrash`/`EmptyTrash` → `Update::Trash`; `ListPhotos(dir)` → `Update::Photos`; `AppColors(palette, apps)` → `appcolors::write` on a blocking thread, then `pkill -USR1 -x kitty` if kitty's file changed | |
| `spectrum.rs` | `parec --device=@DEFAULT_MONITOR@` (else `pw-record` capturing the sink), s16le mono 44.1 kHz | only on `WatchSpectrum(true)`: visualizer shown + a player playing; 30 `Update::Spectrum`/s, none while silent; `App::update` redraws only desks for it |
| `dbus.rs` | helpers: get_all/get/set/call, value conversions, `watch()` match rules | |

Long-running children are started with `services::child()`, which sets `PR_SET_PDEATHSIG` so
they die with the bar. Apps from the launcher go through `launcher::spawn_app` (own systemd
scope via `systemd-run --user --scope`, own process group) so restarting the shell never kills
them. Keep both rules.

`services::Roles` decides side effects: the real shell runs the notification daemon and the
control socket; snapshots run neither.

### Control socket (`ipc.rs`)

`$XDG_RUNTIME_DIR/asterism-$WAYLAND_DISPLAY.sock`, one line in, one line out. `ping` → `pong`
(used for the single-instance guard). Requests parse to `model::Request` and reach
`App::request` as `Update::Request`. Add new commands in `ipc::parse` + `USAGE` + the handler,
with a test in `ipc::tests`.

## Code conventions

- Comments and doc comments say *why*, in plain sentences, in the voice already used
  ("The title slides on with time, once for every bar showing it"). Keep that tone.
- Prefer small free functions and immediate-mode builders over stateful widgets.
- Colours and sizes come from `Theme`'s Material roles; no hard-coded colours. **One deliberate
  exception: the pet's coats** (`pet::draw::coat`) are the animals' own colours (tabby, ginger,
  red fox, sparrow…), because the user asked for it to be lifelike; its "wallpaper" coat and
  everything round it (bubble, bowl, ball) still use the roles. Several old
  names (`color_text`, `color_soft`, `card_deep`, `glow`, `lit`, `warn`) are kept as aliases of
  roles; prefer the role names in new code.
- New config options: field in `config.rs` with a default, documented in
  `config.example.toml`, mentioned in README if user-facing.
- Icons are embedded at build time from `assets/icons/{outline,material,phosphor-fill}` by
  `build.rs`; a missing name in the chosen pack falls back to `material`.
- Don't block the Wayland thread: file walks, icon theme lookups, image decoding and D-Bus all
  happen on the services thread (e.g. `Command::AppIcon` → `Update::AppIcon`).
- Edit with exact, asserted replacements; re-read a file before editing if it may have changed.
- **clippy is clean** (`cargo clippy --release`) but for one warning that appeared with a newer
  clippy, a needless range loop in `appcolors.rs` (left as it was); add no others.
  Don't run `cargo fmt`: the code is hand-formatted with wide lines (no rustfmt.toml), and a
  run would rewrite over a thousand places. Watch `clippy --fix`: it once moved a
  state-changing `take()` into a match guard, which works but hides the change.
- **Night light holds the gamma controls only while warming** (`app/night.rs`): holding them
  overrides any colour calibration and blocks other tools (wlsunset, gammastep). Back to
  neutral → `destroy()` them; a `Failed` control sets `gamma_refused` until night light is next
  turned off.
- **The lock's outside unlock** (`asterism unlock` → a file in `$XDG_RUNTIME_DIR`) means any
  process running as the user can unlock the screen, the same trade-off as swaylock's
  `SIGUSR1`. It's the recovery path from a console; don't remove it without another one.
- **A `SlotPool` buffer's canvas can be longer than w×h×4** (its length is rounded up to 64
  bytes): copy into `canvas[..len]`, never `copy_from_slice` the whole slice (a 1799×1080 GIF
  frame panicked the shell; `present_fill` once had the same trap).
- **Live wallpapers are shm, so frame size is the cost**: converting, the pipe, our copy and the
  compositor's upload all go with pixels, and reading frames back from the GPU is slow, so even
  VA-API scaling to BGRA measured ~19 ms/frame at full size. Measured on the user's laptop
  (1712×1028 nested, a 5 Mb/s 1080p h264): `-threads 1 -filter_threads 1` is both cheaper and
  smaller than ffmpeg's default threads; `-hwaccel auto` at 50 % ≈ 8 ms/frame (~24 % of a core
  at 30 fps), RSS ~150 MB (≈ 80 anon + 75 driver libs); at 100 % ≈ 15–20 ms, ~240 MB. ffmpeg's
  memory is its decoder and filter frames, not the output queue (`-thread_queue_size` changed
  nothing). `live_scale` was 50 by default for that; since 2026-11-24 it's **75** (the user
  found 50 blurred: a twofold stretch by the compositor). Measured then on their 1080p h264
  (3.9 Mb/s) to a 1920×1200 screen, 300 frames, CPU time a frame: 50 % ≈ 10 ms, 75 % ≈ 10.5 ms,
  100 % ≈ 19.5 ms (VA-API and `auto` the same; `auto` logs a harmless CUDA failure first):
  ffmpeg's scaler is no quicker at halving, so 75 costs what 50 did. GPU surfaces (dmabuf) would need EGL/GBM: C
  libraries, ruled out.
- **Buffers for big surfaces come from the surface's own pool** (`BIG_BUFFER` = 1 MB in
  `present`; at most 2 buffers), dropped with the surface. The shared `SlotPool` never shrinks,
  so before this one full-screen panel opened once kept ~27 MB resident for good. Don't make
  whole-output surfaces to show something small (the desktop widgets were one, 9 MB a buffer
  for a clock); fill a whole screen with one colour by a 1-pixel buffer + viewporter
  (`desk::present_fill`). The wallpaper drops its buffer and pool once its frame has come
  (`release_backdrops`).
- **Dragging something whose surface moves with it** (the pet, a desktop widget): never take
  the pointer's position from the moving surface. Event positions are relative to wherever the
  compositor has the surface at that instant, which lags the margins just asked for; adding
  the new margin to an old position overshoots, the overshoot moves it further, and it runs off
  (the user saw the pet fly to the top). Take the press position (exact: nothing has moved
  yet), then add the pointer's own motion (`relative-pointer`, `App::relative_motion`), clamped
  to the output like the cursor. Without the protocol it falls back to surface positions.
- **Don't redraw for news that doesn't concern you**: `App::update` dirties the desks only for
  what widgets show; a part waiting on a frame callback is marked and drawn when it comes
  (`desk_due`), never retried in a loop (hidden under windows, its frame may never come).
- **Memory with big pictures**: `images::tune_allocator()` (first thing in `main`) pins glibc's
  mmap threshold at 1 MB, so decoded wallpapers (tens of MB) go back to the system when freed;
  `images::give_back_memory()` (`malloc_trim`) runs after wallpaper paints, palette and
  thumbnail work. Without them RSS climbed 75 → 250 MB after a few wallpaper changes. Closing a
  panel must call `Painter::forget_surface` (each panel opening is a new surface id). Thumbnail
  decoding is limited to 3 at a time (semaphore in `services::run`).

### Tests (130, +3 opt-in)

Added 2026-12-04 (UI round): `launcher::the_most_used_row_stands_alone_and_keys_keep_their_column`,
`ui::focus_tests::the_keyboard_walks_a_grid_and_a_list`.

Added 2026-12-04 (battery notes): `power` (a low battery is warned of once whatever the level
was: at start, past both lines, unplugged again while low; "full" said once on the charger, not
at start, again only after running down, at a charge limit).

Added 2026-11-25 (power): `power` (steps follow the battery and leave out zeroes, the lid takes
the setting for its case and logind's word for "system", the button is held only for a choice
of its own, the backlit screen from sysfs), `ipc` (`power button`).

Added 2026-11-24 (logo): `logo` (the shipped SVG matches the code, the icon follows the theme).

Added 2026-11-24 (folders): `wallpapers::remembers_recent_folders`, `services::portal::reads_file_uris`.

Added 2026-11-24 (picker): `wallpapers` (finds pictures by kind and words, steps only through
what is shown).

Added 2026-11-24 (bare bar's ink): `theme` (a bare bar takes dark ink over a light wallpaper and
never otherwise; measuring a band's lightness), `palette` (the light scheme has dark ink).

Added 2026-11-24 (privacy): `services::privacy` (readers of cameras and screens in a pw-dump, a
camera no one reads, PipeWire isn't a user), `services::niri::follows_casts`,
`services::hyprland::reads_screencast_events`, `privacy` (readable names, what the settings let
through, what a cast takes and its stop button).

Added 2026-11-24: `settings` (bar items move along and between parts, dropped after an item or
at a part's start, the arrangement lists what the bar leaves out; the comments test also writes
two `[layout]` lists at once), `bar::arrange_tests` (a drop goes to the nearest gap, an empty
part still takes an item), `ipc` (`bar arrange`).

`live` (which files move, ffmpeg's arguments and frame size, a GIF cut/widened/shrunk to the
screen, a GIF played round with transparency and delays, a one-frame GIF doesn't play).

Added 2026-11-23: `widgets` (a resized place keeps its box, a box gives room before it makes
things bigger, handles say which way they pull), `app::desk` (a handle pulls its own edges, the
clock keeps its shape), `pet` (pets keep themselves as the list changes, walks ease in and out
and turns take a moment, a still pet moves a little now and then, a pet is painted only where
it is; the per-animal tests run for all six), `pet::sound` (all ten voices), `ipc` (`pet add`,
`pet N next`), `settings` (rows that do nothing are left out, search says where a setting is,
the day button goes after the clock).

`dock` (a frosted card is see-through, app ids match desktop ids loosely, pinned then open apps with their windows, a click
starts / focuses / cycles, repinning, slots in groups and while carrying, where a carried app
lands, builds and stays empty while hidden, nothing grows at rest, the look's measures, frames on every edge, upright sizes).

`day` (reads a Markdown checklist, writes what it reads, keeps its files in a folder).

`pet` also: runs off when a friend chases it, sleeps on its bed (away and tired), naps beside a
sleeping friend, a calm pet repeats its picture; `ipc`: pet friend commands, screen-text.


`pet` (sleeps while away and wakes with a stretch and a hello, stalks and pounces, follows a
high pointer, ignores a far one, eats from the bowl and bats the ball, purrs when petted and
complains when dropped from high, stays on screen and speaks a few times in ten minutes, draws
every pose in every coat), `pet::sound` (every voice and take: length, peak, not silence; a
meow's pitch falls after its middle; WAV header; files made once), `theme` (icons and widgets follow the wallpaper: blue vs orange, plain, accent with a distinct
"on", colourful groups; widget cards from solid to see-through; frosted cards), `transition` (every kind starts old and ends new, a wipe goes its way, random never repeats,
maps fit; `frame_cost` is an ignored timing), `world` (the repaint key ignores interval and
animation), `appcolors` (terminal colours keep their meaning and read on the background; every file format,
alacritty's parses as TOML), `widgets` (places old `[x, y]` and new `[x, y, scale]`, scaling a
piece, a blur region follows the cards' corners), `spectrum` (FFT of a wave, a tone lands in its band, silence sinks to dots, band edges), `overview` (window maps fit their card), `services::bluetooth` (the agent over a real session
bus: yes, Rejected, passkey; names vs addresses), `services::niri` window rects,
`settings` (writes keep comments, incl. into config.example.toml), `widgets` (synced lyrics),
`dashboard` (ranking, sizes, never ending session processes), `timers` (countdown/pause, focus rounds, stopwatch), `weather` (Open-Meteo parsing, codes),
`night` (curves, schedule), `shortcuts` (niri and Hyprland binds), `clipboard` (dedupe, caps),
`launcher` emoji/ssh, `notifications` rules, `wallpapers` (folder listing, a remembered choice yielding to a config edit, next/random),
`palette` (a dark scheme with light text and rising containers), `bar::kanji_tests` (kanji numerals), `services::polkit` (helper conversation with a pretend helper, picking the user, secrets), `world` (whole opaque picture, repaint key), `services::hyprland` (state parsing, Lua dispatch, legacy fallback, stepping), `services::niri`
(stream parsing, following changes), `ipc` (request parsing), `launcher` (maths, Exec cleaning,
ranking, desktop file parsing). Add tests for any new parsing or protocol logic.

## Current progress (as of 2026-11-24: the first and second rounds from ETEA / caelestia, then
fingerprint, Wi-Fi passwords, Bluetooth pairing, the window overview, the desktop rounds, the
pets, an optimization round, the drag fix, the small everyday round, the day panel, the
temperature gauge, the dock, live wallpapers, see-through widgets and blur, free widget
resizing, any number of pets and three new animals, livelier pets and the Pets page, the
settings regrouped, the day button, a second optimization round, the bar's arrangement, the
privacy pill, the bare bar's ink, the kanji dot below, workspaces shown on niri, the
wallpaper picker reworked, wallpaper folders, sharper moving wallpapers, the logo; newest first)

**State of the tree**: the user's commits up to 17e70b0 hold everything up to the bar's
autohide and the AUR package. After it, uncommitted: the battery notes (2026-12-04, committed by the user as ae7acda), then the
UI round (2026-12-04). Before that, the user's commits up to 9bf9d80 hold everything up to the bar's
arrangement (2026-11-24). After it, uncommitted (all 2026-11-24, installed on the user's
machine): the privacy pill, the bare bar's ink (per item), the kanji dot below, workspaces
shown on niri, the wallpaper picker reworked, wallpaper folders, sharper moving wallpapers.
README brought up to date with all of them the same day, every screenshot remade, then
trimmed at the user's request (993 → 588 lines): it now says what each feature does and how to
reach it, and leaves how things work inside, every option and the code map to this file and
config.example.toml. Keep new README text to that level.

### The dock held out by the edge (2026-12-08, the user: "when I scroll to the bottom and the
dock shows and if I don't focus on the dock then the dock doesn't hide automatically at all";
then, to a first fix that let it go only after a second's rest: "if not focused then it should
hide")

- **Cause**: the 2-px edge strip (`Sensor`) spans the whole edge and `on_sensor` counted as
  busy, so a pointer left anywhere on the screen's foot held the dock out for good. Leaving the
  edge always worked (checked again in nested niri): not the bug.
- **Now** (`app/dock.rs`): only the card holds it out. While it's out, the strip's input region
  has a hole where the card is (`dock_sensor_region`, from `dock_region`; `DockState.card_span`),
  so the screen's last rows there are the dock's (a click on an icon at the very edge lands);
  the pointer on the strip beside it (`dock_beside`, on Enter, on Motion, after coming out) sends
  it down after `hide_delay`, like leaving. Under the card but still on the strip (the
  compositor re-picks the surface only on motion) counts as on the dock (`dock_on_card`, from
  `DockState.along`). `DockState.armed` keeps one wait going, not one per motion. Gone, it
  comes back on a fresh Enter of the strip or a push on against the edge (`dock_push`, from
  `relative_motion`: 40 px of the pointer's own motion toward it, `PUSH`), as with the Mac's.
- `examples/pointer.rs`: `nudge DX DY` (relative motion; niri doesn't flip it with the nested
  output: down is a positive DY).

- **The real cause of "it stays on screen"** (found from a log of the user's own session, which
  showed "dock down" every time while the dock stayed visible): a stalled slide. A panel draws
  only on its frame callback, and asks for one only by presenting; when a frame changed nothing
  (the slide's first step back rounds to the same pixels, likely when it goes down just after
  coming up), `render_panel` returned no damage, nothing was presented, no callback was asked
  for, and the animation never drew again: down in the shell, up on screen. `draw_panel` now
  asks for a frame callback (and commits) when nothing changed but `wants_frames`. Applies to
  every panel. Seen in nested niri with temporary logs: before, after "dock down" one frame with
  no damage and then nothing (`wants_frames` stuck true); after, the slide's 18 frames to the end
  and `wants_frames` false at rest.

Verified: 130 tests, clippy (the old warning only); nested niri, the user's config: on the edge
beside the dock → up, then down after the hide delay; beside, then along onto the card → stays
(its own Enter at the last row), up off it → down; gone, a 50 px push into the edge → up, and
down again (still beside); leaving the edge up into a window → down. A pet walking along the
foot (Overlay, above the strip) takes the pointer where it is: an artefact of the test, the
same on screen. Installed and restarted on the user's machine the same day; **the user confirmed
it works** (the dock goes down beside it and when left).

### The UI and feel round (2026-12-04, the user: "enhance all the UI components and enhance the
user experience too"; after an audit they picked all eight offered: launcher, dashboard, the
bar's right side, empty states; keyboard everywhere, menus close on click, press feedback and
motion, the picker's space)

- **Launcher** (`launcher.rs`): with no query, a MOST USED row (up to `FREQUENT_MAX` 8, by the
  launch counts the ranking already kept; `Launcher.frequent`) over ALL APPS (A–Z, those left
  out), each under a small capital label (`LABEL_H`); a hint under the field ("= maths · > a
  command · >ssh a host · :emoji · ? the web"); the grid uses the height down to 56 px off the
  foot. Keys walk "slots" (`slot_of`, `hit_at`), so ↓ from the short top row keeps its column
  (tested). Page dots jump by `first_on_page`.
- **Dashboard** (`dashboard.rs`): the sort pills became the column headings (`dash.column.*`:
  Name, CPU, Memory; the sorting one underlined in the accent, tooltip "Biggest … first").
  *End* only on the row under the pointer or the keyboard's ring (`build(…, near)`) or while
  armed. Graphs no longer open empty: on `WatchProcesses(true)` the machine service takes a
  baseline, samples again 500 ms later and resets its ticker (`look_now`), so figures show at
  once.
- **Bar's right side** (`bar.rs`): a short hairline divider between modules (`divided()`,
  `between()`: gap = spacing × 2 + 1; not in arrange mode, where the tints mark them); the
  temperature reads "47°C" (was a bare number beside the weather's).
- **Empty states** (`popups.rs` `Col::empty(key, icon, headline, hint)`): media with no player
  ("Nothing playing", then "Open APP" rows for players among the desktop files, asking
  `LoadApps` if needed); notification centre "You're all caught up" (the hint says when do not
  disturb is on).
- **Keyboard in panels** (`ui::next_focus(pieces, current, Toward)`, tested; `App::panel_keys`):
  the control centre, dashboard and desktop menu take arrows (by geometry: ahead + 2 × aside,
  aside measured to the piece's nearest edge, so a wide slider is reachable), Tab / Shift+Tab
  (reading order), Enter/Space (the piece's left action; the first press with nothing focused
  just puts the ring on the first), ← → on a slider nudge it. The ring: a 2 px accent
  `widgets::outline` 3 px round the piece (`ringed`), part of its damage hash. Hover glow is now
  pointer-only.
- **Menus close on click when opened by a key** (`app/catcher.rs`): with no serial there's no
  grab, so `open_menu` puts up `asterism-catcher`, a clear Top layer over that output (1-px
  buffer, `present_fill`), input everywhere but the bar's band and the menu's place (from the
  popup's configure, `PopupSurface.placed`); a press on it closes the menu, a press on the bar
  goes to the bar (another item opens its own menu, with a grab). Dropped in `close_menu`.
- **Press feedback and motion**: a pressed small button (not rows, not bar items: `dips`)
  shrinks to 0.96 round its centre in panels and menus; pressed rows' state layer darkens.
  Panels fade out as fast as they come in (`app/fade.rs`: the last frame blended down,
  `(1−t)²` over `t.fast`, no input or keys meanwhile, a fallback timer for screens that send
  no frames); not the dock (it slides) or Settings (a window).
- **Wallpaper picker** (`wallpapers.rs`): columns chosen among the widest that fit up to two
  more, whichever fills the screen best (7 × 5 on 1920×1200), not a fixed width with margins.
- Snapshots: `--focus KEY` and `--hover KEY` now also reach `--panel control|dashboard|…`
  (`preview(…, focus, hover)`).

Verified: 129 tests; clippy (only the old appcolors warning); snapshots: launcher (empty and
typing), dashboard (live figures at open, headings, End on the hovered row and on the ring),
the bar's dividers in transparent, line and frame, the temperature, media and notification
empty states, the control centre with the ring on a tile and a slider, the picker 7 × 5;
nested niri: the control centre still mapped 50 ms after closing and gone after 1 s (the fade),
`msg menu calendar` → `asterism-catcher` mapped; a pretend click inside the menu kept it, one
beside it closed it (and the catcher), one on the bar's volume opened the sound menu.
**Not verified (needs the user)**: keys in the control centre, dashboard and desktop menu; the
press and the fade by eye (the nested window got few frames); a Mod+N menu closed by a click
on their screen (and on the HDMI monitor); the launcher's top row with their own counts.
Installed and restarted on the user's machine the same day.

Fixed after the user's screenshot the same day (the control centre's session row): the five
buttons were opaque `container_high` discs, grey on the frosted card, jammed 4 px under the
divider, and `lift` pieces (the bar's style), so in a panel their hover was a 52×40 rounded
rectangle and the keyboard ring skipped them. Now a hairline ring (`widgets::outline`, nothing
inside; armed: `error_container`), `highlight`, `SESSION_GAP` 8 px under the divider. In
`render_panel`, square pieces get a round hover layer and a round ring; the ring no longer
skips `lift` pieces (the music buttons, Clear all, which is now as wide as its words), and
short pieces (< 28 px) get 6 px at the ring's ends. Checked by snapshot at 1×.

**Corners** (the same day, the user with two screenshots, the control centre and the calendar:
"make these less rounded and others to where panel opens"): top-level `corners` = rounded (16,
default) | small (8) | square (0) → `Theme::radius` (`theme::corner_radius`, `corners_name`).
`Theme::round(r)` scales a radius drawn for the usual 16 (`r × radius / 16`); every box in
menus and panels uses it: cards (menus, control centre, day, dashboard, toasts 18, password
cards 22, the frame's drawers 14, the picker's folder list), tiles, hover layers (panels 12,
menus 10), notes and text fields, album art and pictures, graph boxes, overview cards, picker
thumbnails, clipboard rows, Settings' arrange columns and galleries (its cards already used
`t.radius`). Circles and pills (discs, pill buttons, the OSD, chips, calendar days) stay round;
desktop widgets and the dock keep their own (the dock's "rounded" is `t.radius`, so it follows).
`outlined` clamps its inner radius at 0. Settings → Look → Shape → Corners. Set to "small" in
the user's config at their request. Test `corners_round_every_box_alike`; snapshots of the
control centre (rounded vs small, square), calendar, toasts, day, dashboard, polkit card.

**The dock and widgets' corners; the dock's hiding like the Mac's** (the same day, the user: "make
the dock and widgets less rounded too, also check the dock auto hide too it's not working
perfectly like mac os doc"):

- Widgets follow `corners`: `widgets::card` (20 → `t.round(20)`), `card_radius(kind, t)` (the
  blur's shape; tested at small = 10), the note's paper, album art and photos, the editor's
  frames (`t.round(20) + 6`). The dock keeps its own `[dock] corners` (the user's: small, 6 px)
  but its inner shapes now follow it (`Geometry::roundness` = card radius / 16, pill 1): the
  hover square, the initial's tile, the name (min(h/2, card radius); a pill only with "pill").
- **Hiding**: the dock came out the instant anything touched the edge's 2-px strip. Now
  `[dock] show_delay` (200 ms, 0–1000; Settings → Dock "Comes out after"): the pointer must stay
  on the strip that long (`dock_show_soon`, generation `DockState.show_gen`, a leave cancels), so
  brushing past doesn't bring it, as with the Mac's `autohide-delay`. `hide_delay` default 450 →
  300 (the user's config has none). The slide is solid (no fade; the blur follows the card all
  the way) and eases out coming up, in (`Ease::InCubic`, new) going down. Trace logs: `dock
  region …` (every input region set) and `pointer Enter/Leave on SURFACE` (app/mod.rs
  `pointer_frame`).
- Found while testing, an artefact, not a bug: in nested niri off screen, input reaches clients
  late and in batches, but niri picks the surface under the pointer at once, so moving up from
  the strip went to the wallpaper (the dock's new region hadn't arrived yet) and the dock went
  down while "under" the pointer; the installed build did the same. Resting 2.5 s on the edge
  first (several batches), edge → dock → along → off past the 24-px slack → down all worked.
  A pause on the edge can't be timed there (Enter and Leave arrive together); a brush that came
  and went did not bring it out.
- **Not verified (needs the user)**: the feel of the pause and the slide on their screen.
- Installed and restarted on the user's machine the same day (also the corners before it).
- **Then (the user: "when dock comes from hidden, and dock is shown and loose focus, the dock
  doesn't auto hide at all")**: the input region while out was the card + `SLACK` 24 px + the
  room icons grow into (`lift`, 15 px at size 44) even with magnify off, so an invisible band
  39 px tall above the card (and 24 px each side) still counted as the dock: the pointer there
  kept it out, and clicks there (meant for the window under it) went to the dock. Now `SLACK` 6
  and the growing room only with `magnify` (`dock_region`). Nested niri: the pointer leaving at
  6 px above the card (surface y 47, was 19) → down. Also checked there, all hiding: up past the
  dock, along the bottom edge then up, a click on an app then away, its right-click menu (the
  dock stays while it's open and goes after). The apps button opens the launcher, which sends it
  down at once (the pointer is on the launcher).
  Installed and restarted on the user's machine the same day.

### Battery notes (2026-12-04, the user: "the battery notification doesn't work correctly, when
there is low battery it doesn't give notification, when battery is full it should also give
notification")

- **Cause**: the warning fired only when two readings in a row straddled the line (`was > line
  && now <= line`, and only if the previous reading was present). A battery already low when the
  shell started, unplugged when low, or lower after a sleep was never warned of.
- **Now** (`power::BatteryWatch::news(old, now, low, critical, full)` → `BatteryNews`, pure,
  tested; `App::battery_watch`, used in `notice`): by the level itself, in whole percent (15 %
  read back as a fraction is 15.000001). Draining (`on_battery && !charging`): critical once,
  else low once, until plugged in. Plugged in: "Battery full" once when `full` (UPower state 4) or
  ≥ `[notifications] battery_full` (new, 100; 0 off; lower for a charge limit; this laptop's
  `charge_control_end_threshold` is 100), not for a battery already full when the shell came,
  again only after it ran 5 points below the line. A change between plugged and draining takes
  the last battery note back (`Withdraw`), so a critical warning (stays until answered) goes
  when you plug in, and "full" when you unplug.
- **Tags**: `Note.tag` (`&'static str`); notes with one tag replace each other (`replaces_id`),
  `Command::Withdraw(tag)` → `CloseNotification`. The services thread posts notes one after
  another in `post_notes` (so a withdraw can't overtake the note replacing it), keeping the id
  each tag last got from the daemon's reply (any daemon, often ours). Battery notes use
  "battery", the timer's "timer" (a focus round's note replaces the last).
- Bluetooth devices are warned of at `battery_low` (was a fixed 15), again after +10.
- Settings → Notifications → Battery (was "Battery warnings"): "Full at". config.example.toml,
  README (notifications section, config table).

Verified: 127 tests; nested niri on a private bus with `dbus-monitor` and `battery_low = 80`
(the real battery at 70 %, draining): "Battery low · 70% · 1h 26min left" posted at start;
two short countdowns: the second Notify carried `replaces_id` 2. Settings search snapshot.
**Not verified (needs the user)**: a real low battery, plugging in taking it away, "Battery
full" at the end of a real charge (only by test).

### The AUR package (2026-12-03, the user: "make it installable via paru or yay")

`packaging/aur/asterism-git/` (PKGBUILD + .SRCINFO): builds the GitHub repo's `main` (so it
gets only what's pushed), Arch's Rust guidelines (`cargo fetch --locked`, `--frozen` build and
`check`). Installs `/usr/bin/asterism`, `contrib/asterism-settings.desktop` + the mark in
hicolor, the user unit at `/usr/lib/systemd/user/asterism.service` (ExecStart rewritten to
/usr/bin by `sed`), README and config.example.toml under /usr/share/doc/asterism, and every
bundled licence (GPL, OFL ×2, Apache ×2, MIT, Unicode-3.0). depends: libxkbcommon, curl (weather,
lyrics, covers), glibc, gcc-libs; every spawned tool an optdepend. `contrib/asterism.service` no
longer says "ETEA top bar". After changing the PKGBUILD: `makepkg --printsrcinfo > .SRCINFO`.
Publishing is the user's (their AUR account): the AUR repo `ssh://aur@aur.archlinux.org/asterism-git.git`
takes only PKGBUILD and .SRCINFO. Verified: `makepkg -f` in scratch from 0bd3e35, check() 125
passed, the package's files and unit, its binary runs; not installed on the user's machine
(their niri starts ~/.local/bin/asterism). The names asterism, asterism-git, asterism-bin were free.

### The bar hides; the dock's hiding fixed (2026-12-03, the user: "add a setting to make the bar
auto hide, also the dock auto hide is not working correctly"; the dock: won't come up, hides
while in use, won't go away; the bar: also out on a keybind)

- **Dock, found**: in, only a 2-px strip as long as the card (~250 of 1920 px, centred) took the
  pointer, so touching the edge anywhere else did nothing. The other two symptoms didn't
  reproduce in nested niri (driven with the new pretend pointer: edge → up, onto an icon, away,
  click, the right-click menu closed beside it or on another icon); fixed what could cause them:
  input-region changes waited for the next drawn frame (now committed at once, `dock_region`),
  the region while out was the card's exact edges (now `SLACK` 24 px round it), and a missed
  leave or release kept `inside`/`press`/`carry` set for good (now an enter or press on any
  other surface of ours clears them: `dock_pointer_elsewhere`).
- **Dock's reveal**: `Sensor` (`app/dock.rs`): a Top layer `asterism-dock-edge`, anchored to the
  dock's edge and both ends, 2 px, zone 0 (inside a bar on that edge, like the dock), a 1-px clear
  buffer by `present_fill`. Made after the dock, so it's above it: the last rows count as the
  dock (`on_sensor` in `dock_busy`). Only while `autohide`; dropped with the dock.
- **Bar** (`app/autohide.rs`): top-level `autohide` (false). `BarSurface { out, inside, hide_gen,
  revealed }`; `bar_wants_out` = not hiding, or out (pointer came, `msg`), or inside, or its menu
  open, or arranging; `sync_bar_reveal` (start of every `flush`) applies it: the input region
  (the bar, or a 2-px strip on the screen's edge) with its own commit, and a redraw.
  `render_bar(…, out)` slides the bar off its edge with `bar.out` (`t.normal`) and draws nothing
  once in. Enter on a bar → out; leave → in 500 ms later; enter on any other surface clears
  `inside` (`bar_pointer`); a closed menu → in after the same wait (`bar_menu_closed`). `msg bar
  show|hide|toggle` (`Request::Bar`): out for 3 s unless the pointer comes. Not with `frame`
  (`bar_hides`; the Settings row is left out there).
- Zone 0 while hiding (`bar_zone`, in `place_layer`, reapplied on reload). Panels that sat off
  the bar by its zone (exclusive 0, anchored on its edge: control centre, day panel, dashboard,
  toasts, song card, OSD) get `bar_overlap()` added to that margin in `open_panel_on`, the peek
  card too, so they stay where they were and clear of the bar when it comes out; the dock (to the
  screen's edge) and its menu (`bar_zone`) don't.
- A bare bar (`transparent`) that hides gets the `line` strip and no light/dark ink by the
  wallpaper (`backed` in `render_bar`): it comes out over windows.
- Settings → Bar → Layout → "Hide it". config.example.toml, README (the bar, the dock, config
  table, commands).
- `examples/pointer.rs` (see Verifying changes). Trace logs `dock edge:`/`dock:` for the dock's
  enters and leaves.

Verified: 125 tests (`ipc` bar show/toggle, settings: the row is left out with frame); Settings
snapshot; nested niri with the user's config + `autohide = true`: the window 1080 → 1116 tall
(the bar's room given), the top edge brings the bar out (a strip over the window), away → in
after 500 ms, `msg bar show/toggle`, a live edit off → out and 1080, on → 1116; `msg menu
calendar` brought it out and it went in after; the control centre's card below the bar's place;
the dock from the far left and far right of the edge, staying up along the edge and on an icon,
going down 450 ms after leaving the slack. **Not verified (needs the user)**: both on their real
screen with real hands (speed of the reveal, the slack's feel, the dock's earlier "hides while I
use it" / "won't go away"), the bar's slide by eye, the bar on HDMI, a bottom bar.

### Power: dim, screens off, sleep, the lid and the power button (2026-11-25, the user: "setup
the power option, like when the screen will be dim, when the screen will be off and when it will
suspend and so on"; picked all four steps + lid/button, two sets of times, backlight + a dark
veil, the "balanced" times)

Before: only `[lock] idle` (10 min); nothing dimmed, turned the screens off or slept (no
swayidle/hypridle, niri has no idle timeouts).

- **Steps** (`src/power.rs` `steps`, `app/idle.rs`): one ext-idle-notify v1 watch per step
  (`App::idle_watches`, kept in step every tick, only changed ones remade; v1 honours
  idle-inhibit, so videos and Stay awake hold them all off). Plugged in / on battery
  (`model.battery.on_battery`): dim 5/2, lock 10/5 (`[lock] idle`, new `idle_battery`), off 15/7,
  sleep 30/15 (`[power] dim, off, suspend` + `_battery`); `off_locked` (1 min, screens off once
  locked: acts only if `lock::running()`). Resumed undoes dim and off. Sleep is skipped while a
  player plays (its watch is dropped and remade, so it asks again after the same time).
- **Dim**: `Command::Dim(Some(share))` → the brightness service remembers the raw level, fades
  down in 12 × 60 ms (never up; a command mid-fade stops it), `Dim(None)` puts it back at once;
  `SetBrightness`/`Step` while dimmed forget the saved level. `Brightness.dimmed` (+ 2 reads of
  settling after) keeps the OSD away; `Brightness.output` = the backlight's connector from sysfs
  (`power::backlight_output`: …/card1-eDP-1/amdgpu_bl1 → eDP-1). The backlight is used only when
  that connector is one of the shell's outputs (a nested shell must not dim the real screen).
  Every other output gets a `Veil` (`app/power.rs`): Overlay layer `asterism-veil`, empty input
  region, a 1-px black buffer (`desk::present_fill`) faded to `veil_alpha(dim_level)` (30 % →
  0.6) over 720 ms by a 40 ms timer; dropped on resume.
- **Screens off**: `Command::Monitors(bool)` → niri `PowerOffMonitors`/`PowerOnMonitors` (niri
  wakes them itself on input), Hyprland `dpms off|on` (Lua form `hl.dsp.dpms({ action = … })`
  is a guess, with the usual fallback); on again on resume (`App::screens_off`).
- **Lid and button** (`login.rs`): while `power::takes_lid`/`takes_button` (any choice but
  "system"), the shell holds logind's `handle-lid-switch` / `handle-power-key` with a "block"
  inhibitor (`Command::TakePowerKeys`, sent from tick when it changes); if the shell dies the
  fd closes and logind takes them back. The lid is read from UPower's `LidIsClosed`
  (PropertiesChanged on /org/freedesktop/UPower) and logind's `Docked` → `Update::Lid`;
  `power::lid_act` picks `lid` (battery) / `lid_plugged` ("same" = as battery) / `lid_docked`,
  "system" meaning logind's own word for that case (`Update::SystemPower` read at start:
  HandleLidSwitch, …ExternalPower, …Docked, HandlePowerKey, CanHibernate). The button reaches
  the shell only through a compositor bind to `asterism msg power button` (`Request::PowerButton`);
  "menu" opens the session menu (over the lock: screens off instead). Sleep etc. go through
  logind's Suspend/Hibernate/PowerOff(false); lock-before-sleep still runs on PrepareForSleep.
- **Settings → Power** (page 7, was "Lock"; icon `power`): Plugged in / On battery (only with a
  battery) steppers, Screens (dimmed to, off once locked), The lid (three choices; "System
  (sleep)" names logind's), The power button (says it needs the bind), Lock (before sleep,
  fingerprint, Lock now). Steppers in minutes now say "Never" at 0 (wallpaper interval and
  live_idle too). Hibernate is offered only when logind can (the user's machine: "na").
- On the user's machine (checked): logind lets the user take both keys (`systemd-inhibit`
  test); HandleLidSwitch suspend, …Docked ignore, HandlePowerKey poweroff; the backlight is
  amdgpu_bl1 on eDP-1. Their config has no `[power]`, so the defaults reach them (lid and button
  stay logind's until changed). Their backlight read 0 of 65535 at the time (set by them).

Verified: 125 tests; Settings snapshots (top and scrolled); nested niri with a test config
(dim 1, off 2, sleep 0, lock 0): watches armed, `idle: Dim` → `asterism-veil` mapped (a
nested screenshot shows the screen darkened, bar included) and no backlight command (winit
isn't backlit), `idle: Off` → niri took PowerOffMonitors; a live edit to `dim = 0` dropped the
Dim watch and the veil; `button = "menu"` → the handle-power-key inhibitor appeared in
`systemd-inhibit --list`, `msg power button` opened the session menu, and back to "system" it
was released. **Not verified (needs the user)**: the backlight fade and coming back on the
real screen (and no OSD for it), the veil on the HDMI monitor, waking from screens off,
sleeping after 30/15 min, closing the lid with a choice of their own, the power key with the
bind, the battery set switching on unplug. Installed and restarted on the user's machine the
same day; they chose not to add the power-key bind to niri.

### The logo, and Settings in the dock (2026-11-24, the user: "generate the optimal logo for this
project and also show logo in dock when setting is opened")

- **The mark** (`src/logo.rs`, `assets/logo/asterism.svg`): the one flourish the look allows, an
  asterism. Five stars in Cassiopeia's W, of a few sizes, joined by a 5-unit line that stops 8
  units short of each (as the bar's busy workspaces are joined), the last and brightest in the
  accent with a ring at 55 %; on a dark rounded tile (radius 60 of 256) with a hairline. A first
  try (four even dots rising left to right, the line through them) read as a stock chart; the W,
  the uneven sizes and the gaps make it a constellation. Checked at 256, 64 and 32 px.
- One geometry (`STARS`, `segments()`), drawn twice: `logo::icon(theme, px)` (tiny-skia, in
  `Colours::of(theme)`: surface tile, outline_variant edge, outline line, text stars, primary
  bright star and ring) and `svg()` in the default scheme's colours. The test
  `the_shipped_logo_matches_the_code` fails if the file drifts; `ASTERISM_WRITE_LOGO=1` rewrites it.
- **Settings in the dock**: its app id `asterism-settings` (`logo::SETTINGS_APP`) has no desktop
  file, so the dock showed an "A" tile and "Asterism-settings". Now `App::own_icons` puts the
  mark, drawn in the theme, into `model.app_icons` at start, in `repaint_everything` and on
  reload (so it follows the wallpaper), and redraws the dock; the services thread ignores
  `AppIcon` for it (it would overwrite with None); closing the launcher keeps it.
  `dock::pretty` names it "Settings". The overview and the workspace preview use the same icon.
- `contrib/asterism-settings.desktop` (Exec `asterism msg settings open`, Icon `asterism`,
  StartupWMClass `asterism-settings`; desktop-file-validate clean). Installed by hand (README) it
  also puts Settings in the launcher, named "Asterism Settings". Installed on the user's
  machine at their request (~/.local/share/applications/asterism-settings.desktop and
  ~/.local/share/icons/hicolor/scalable/apps/asterism.svg); the launcher finds it ("asterism"),
  drawn with the themed mark (its entry id is the window's app id, so `own_icons` covers it).
- Snapshots draw the mark too; `--demo` now has a Settings window on workspace 3 (README
  `dock.png` hovers it, `overview.png` shows it; the other shots were left as they were).
- README: the mark above the title; two optional install lines.

Verified: 121 tests; the SVG at three sizes; a dock snapshot with the user's dock settings
(Settings with the mark in the wallpaper's teal, named on hover); README dock and overview
remade. **Not verified (needs the user)**: opening Settings and seeing it in the dock live.

### Sharper moving wallpapers (2026-11-24, the user: "why does video wallpaper gets blured")

`live_scale` defaults to 75 (was 50; see Code conventions for the measurements). The user
picked 75 over 100 (sharp, about twice the CPU); their config has no `live_scale`, so the
default reaches them. config.example.toml and README updated.

### Wallpaper folders (2026-11-24, the user: "There should be an option to select wallpaper
folders")

- **Picker**: the folder under the title is now a pill button (`wallpapers.folder`, "~/… ▾",
  tooltip) beside the count; it opens `Picker::folder_list` (`Picker.folders`,
  `Action::WallpaperFolders(bool)`): a full-screen catcher (click outside closes it), then a
  `Prim::Card` 420 wide under the button with "Choose a folder…" (`Action::ChooseWallpaperFolder`),
  LATELY (up to 5 of `recent_folders()`, the one shown ticked) and AROUND THIS ONE ("Up to"
  the parent, up to 8 `subfolders()`, hidden ones left out). Snapshot `--query folders`.
- `wallpapers::remember_folder` keeps six in `$XDG_STATE_HOME/asterism/wallpaper-folders`,
  newest first, gone ones dropped (tested `remembers_recent_folders`); `short()` writes paths
  from `~`.
- `App::set_wallpaper_folder(dir)` remembers it and writes `[wallpaper] directory` through
  `set_setting`; `App::reload` rebuilds an open picker whose folder changed (keeping the kind
  shown) and drops the old thumbnails. The rotation follows (it reads `directory`).
- **The desktop's dialog** (`services/portal.rs`): `choose_folder` asks
  org.freedesktop.portal.FileChooser.OpenFile (directory, modal, current_folder as a
  NUL-terminated `ay`, accept label "Use this folder"), listening first on the Request path made
  from our unique name and a `handle_token`; the Response's first `uris` → `path_of` (file://,
  %-escapes; tested `reads_file_uris`). `Command::ChooseFolder(start)` → `Update::FolderChosen`.
  The picker (Overlay, exclusive keyboard) would cover the dialog, so it closes first and comes
  back after, only if the dialog was asked from it (`App::folder_asked: Option<bool>`). On the
  user's machine the backend is xdg-desktop-portal-gtk.
- Settings → Wallpaper → Picture: "Wallpaper folder" (says which, a Choose… button).

Verified: 119 tests; snapshots of the folder list (scratch state with two recent folders) and
the Settings row. **Not verified (needs the user)**: the portal dialog itself (it would open on
their screen), picking from the list, the grid reloading.

### The wallpaper picker, easier (2026-11-24, the user: "increase the user experience in
wallpaper selector, also I cannot find any option for the live wallpaper")

The live options existed (Settings → Wallpaper → Moving wallpapers) but nothing led there, and
their one GIF was one of 234 thumbnails over 12 pages with a tiny play mark. `wallpapers.rs`:

- `Picker { query, show: Show::{All, Pictures, Moving} }`; `shown()` (kind + every typed word
  in the name, any case/order), `counts()`, `step`/`jump_to_end` move through what's shown,
  `refilter` keeps the pick if still shown else the first, `type_text`/`erase(word)`. `selected`
  stays an index into `list`, so `Action::Wallpaper(index)` is unchanged. Tested
  (`finds_pictures_by_kind_and_words`, `steps_only_through_what_is_shown`).
- Layout: title + "folder · N pictures · M moving" + Shuffle; a search field (`wallpapers.query`,
  launcher-like pill with caret, "Type to find a picture") and chips All/Pictures/Moving with
  counts (`Action::WallpaperShow`); the grid; page dots over a foot of options, centred:
  Fill Cover/Whole/Stretch, Change by itself Off/5/15/30 min/1 hour (`EVERY`), a "Play moving
  ones" switch, More settings (`Action::OpenSettings(2)`: closes the picker, opens Settings on
  the Wallpaper page). The options are `Action::SetSetting` pills (`pill`, `switch`, `divider`
  helpers); `View.settings` says which is lit; `App::reload` redraws the picker. Moving
  thumbnails carry a "▸ GIF"/"▸ Video" pill. Empty results say why (no match / no moving ones,
  with the kinds that count / no pictures).
- Keys: typing goes to the search (so R no longer shuffles: Ctrl+R), Backspace / Ctrl+Backspace
  / Ctrl+U, Esc clears the words then closes, Home/End within what's shown.
- Snapshot: `--panel wallpapers --query moving|pictures|find:WORDS`.

Verified: 117 tests; snapshots with their folder (all, moving, a search at 1280 wide, no
match). **Not verified (needs the user)**: clicking the chips and options, typing, More settings.

### Workspaces shown on niri (2026-11-24, the user: "why does it shows only 2 workspace name in
niri"; picked a fixed count in the bar over persistent named workspaces in niri's config)

niri keeps only the workspaces in use and one empty one after them, so the bar showed 2. Now
`pages` (was Hyprland-only, 4–10, default 8) is also niri's minimum: `bar::pages` adds cells
after niri's own up to it, with made-up ids (−idx, so `page.-7`, never mistaken for real ones:
the peek finds no workspace for them) at opacity 0.6; a click focuses niri's empty workspace
(the output's last, `empty_one`), which niri then numbers next in line, so 七 with two in use
lands on 三. Tooltips of empty ones say "Workspace N · empty". Settings → Bar → Layout →
"Workspaces shown" (stepper 4–10). config.example.toml and the comment on the user's own
`pages` line updated (value unchanged, 8). Verified: snapshot at 1× with their real two
workspaces (一 current, 二 niri's empty one, 三–八 faint), Settings search; 115 tests. **Not
verified (needs the user)**: clicking a faint one.

### The bare bar over a light wallpaper (2026-11-24, the user: "the bar accent border is not
okay when there is light background")

Their bar is `style = "transparent"`: nothing behind it, but drawn in the dark scheme's roles,
so over a light picture the light text, pastel rings and the accent underline washed out
(reproduced by snapshot over a made-up light gradient). Now:

- `palette::light_from_source` (the same TonalSpot theme's `schemes.light`, through a shared
  `roles`). `Theme::with_palette` gives a transparent-style theme `light_ink: Option<Box<Theme>>`
  built from it (`Theme::build(config, p, own_text)`; your `[colors] text`/`text_soft` are left
  out of it, being for dark grounds). Other styles stand on their own surface: no `light_ink`.
- The wallpaper painter measures the band under the bar (`theme::Ground::measure`: the mean
  linear luminance of `reserve()` rows on the bar's edge, in slices of ~8 px across the width,
  every 2nd pixel and row) and sends it with the picture (`Painted.under_bar` →
  `Backdrop.under_bar`); a changed ground repaints that output's bars in full.
- **Per item, not per bar** (the user's moon wallpaper, the same day: one average for the whole
  bar turned it all dark, and the ends over the night sky were dark on dark). `render_bar` takes
  `ground: Option<&Ground>`; it builds the items with the usual theme, marks those whose own
  span is light (`Ground::light(from, to)`, fractions of the output's width, `wants_dark_ink`
  > 0.22, a little past where the two inks' contrast is even), and only if any is, builds again
  with `t.ink(true)` (same keys and geometry; the animator is idempotent for a repeated target)
  and swaps those pieces in. Each piece's underline and compositing use its own ink (`inks`,
  parallel to `all`); the tooltip pill takes the ink of the ground it sits over.
- Snapshots do the same (`snapshot::ground_of`) for the bar and `--panel wallpaper`.
- Menus, the control centre and other cards keep the dark scheme (they have their own cards).
- Live wallpapers are measured on their still (first frame); a change of picture switches the
  ink as its animation starts. No wallpaper drawn by the shell → the usual ink.

Verified: 115 tests (`measures_how_light_the_ground_is_along_the_bar`: a light middle, dark
ends); snapshots over a light gradient (all dark ink) and over their moon wallpaper (the left
end and the right status icons light over the sky, the middle and the tools on the moon dark).
**Not verified (needs the user)**: on their screen, the second monitor's bar.

### The privacy pill (2026-11-24, the user picked "privacy dots" from a list of new features)

A tonal pill (`primary_container`, icons `on_primary_container`, radius h/2) at the start of
the status module while an app uses the microphone, a camera or the screen, one icon each
(`microphone`/`microphone-off` when muted, `camera`, `screen-share`: the last two hand-drawn in
all three packs like the thermometer; a paused cast's icon at 45 %). Tooltip
`InUse::summary` ("Microphone: Firefox · Camera: Firefox · Screen: OBS"); click `Kind::Privacy`,
right-click mutes the mic. It replaced the old `status.listening` icon (so `Theme::mic` went).

- **Microphone**: `audio.listening` as before (pactl source-outputs, monitors and corked left out).
- **Camera** (`services/privacy.rs`): inotify OPEN/CLOSE on each video node (not all of /dev:
  /dev/null is opened constantly), CREATE on /dev for hotplug; 300 ms after a burst, `/proc/*/fd`
  links to /dev/video* (~415 processes, only on events). Held by pipewire/wireplumber → the apps
  linked to a camera node in `pw-dump` (none = PipeWire probing = not in use). Opening is what
  turns a camera on, so an app that holds it open without streaming counts as using it.
- **Screen**: niri's `CastsChanged` / `CastStartedOrChanged` / `CastStopped` (niri-ipc 26.4:
  stream_id, session_id, kind, target Output{name}|Window{id}|Nothing{}, is_active, pid (wlr
  only), pw_node_id) kept in `Niri::casts`; the app named once per stream (`name_casts`: the pid's
  command for wlr-screencopy, else `Graph::readers(pw_node_id)`), retried three times a second
  apart while a reader isn't linked yet. Model: `CompositorState.casts: Vec<Cast { stream,
  session, app, target: CastTarget, active }>`. `Command::StopCast(session)` → niri's
  `{"StopCast":{"session_id":N}}`. Hyprland: `screencast>>STATE,OWNER` → one cast per app
  reading a non-camera Video/Source in PipeWire (`Graph::screen_readers`), session None (no stop).
- **Names** (`src/privacy.rs`): `app_name` = the desktop file's name (`dock::entry`, so only once
  `model.apps` is loaded, i.e. after the dock first came up), else kept when it has capitals,
  else `dock::pretty` ("zoom" → "Zoom").
- **Menu** (`popups::privacy`, 320 wide): "In use", MICROPHONE apps + "Mute the microphone"
  switch, CAMERA apps, SCREEN rows (app, target · paused) and a stop button per session ("Stop
  sharing", or "Stop APP"/"Stop TARGET" beside others; Hyprland: "Stop it from the app that's
  sharing."). Empty: a note. `msg menu privacy`.
- Config `[privacy] microphone, camera, screen` (all true); Settings → Bar → Privacy (three
  switches); config.example.toml and README (bar section, menus, `msg`, code map).

Verified: 112 tests; snapshots of the pill hovered and the menu in place (sample data); camera
for real via the snapshot's services: a process opening /dev/video0 (no streaming) showed
"Camera: Sleep" within the settle, and the list emptied when it closed (debug log). **Not
verified**: a real screencast. Nested niri can't cast ("no GBM device available", tried with its
Mutter ScreenCast API on a private bus with `debug { dbus-interfaces-in-non-session-instances }`),
and nothing on the machine does wlr-screencopy. So niri's cast events, the app naming from
PipeWire and Stop are checked only against the documented format (tests). Also not verified: a
real app using the camera through PipeWire (browsers' PipeWire camera), Hyprland, the menu by
pointer, right-click mute.

### The bar's arrangement (2026-11-24, the user: "implement the feature to change the position
of the items in the bar")

The order was only `[layout] left/center/right` in the file. Now Settings → Bar has an
"Arrangement" group with one row, "What sits where" (`settings::arrangement`,
`Control::Arrange { parts, hidden, picked, usual }`, drawn by `arrange_pieces` under its label
across the row's whole width): the three parts as columns of chips (icon + name from
`BAR_ITEMS`; unknown names keep their own), the items left out under "Not in the bar", and for
the picked item ‹ Earlier / Later › / Take it off, plus "Usual arrangement" when it isn't.
Click a chip to pick it (`Action::SettingsBarPick`, `Settings.bar`, passed to `rows` in the new
`Pick { pet, bar }`); with one picked, the other parts are outlined in the accent and a click on
one sends it there.

- Moves are pure (`settings::arrange_bar(parts, &BarMove)`, tested): Earlier/Later swap within
  a part and step over its edge into the next part (to its end going left, its start going
  right); `To(item, part)` lands next to where it came from (its start moving right, its end
  moving left; back from "not in the bar", the right part's start, before status); `Off`;
  `None` when nothing would change, which also dims the button.
- `Action::BarArrange(BarMove)` → `App::arrange_bar` writes the three lists in one go
  (`settings::write_all`, `App::set_settings`: one read, one write, one reload); `Usual` takes
  them out of the file. `settings::write` is now test-only.
- Snapshot: `--panel settings --query bar:ITEM` (Bar page, ITEM picked); any settings query
  takes `@PX` to scroll.

Verified: 102 tests; snapshots at 1200 and 760 wide, an item picked in a part and a hidden one
picked (scratch config with items left out). **Not verified (needs the user)**: clicking
through it, and the bar on screen following each move.

**Dragging on the bar** (same day, the user: "can we also drag items directly on the bar to
reorder"; picked both arrange mode and a modifier drag). The modifier became the **middle
button**: Wayland sends `wl_keyboard.modifiers` only to the client with keyboard focus, and a
click on the bar (keyboard None) doesn't give it, so Ctrl can't be seen. Left presses can't
wait to tell a click from a drag either: menus open on press, and the xdg popup grab needs a
button still held (smithay checks the serial against the live grab).

- `bar.rs`: `Ctx.arrange: Option<&Arranging { mode, carry: Option<Carry { item, x, grab, off,
  moved }> }>`; `region` keeps each module's name; `Layout.placed: Placed { spans, anchors,
  gap }` (each item's extent and part; where an empty part would take one). `Placed::slot`
  (tested): the nearest place between the other items, in any part (`Slot { part, after, x }`);
  `Placed::at`. Arrange mode: a tint behind each item (`arrange.back.*`, stronger hovered), an
  empty `arrange.grab.*` piece over it (blocks, tooltip "NAME · drag to move", Grab cursor), no
  underline, and a Done pill (`@done`, `Action::ArrangeBar(Some(false))`) at the end of the
  right part. Carrying (once moved): the item faint in place, a copy on a lit card under the
  pointer (`ghost.*`), a 3 px accent mark at the slot; pulled > 40 px off the bar, the copy at
  45 % and no mark.
- `app/arrange.rs`: `App::bar_arrange` (mode) and `bar_carry: Option<Carrying { bar, carry,
  press, middle }>`; `bar_pick_up` (from `press`: middle on any item, left on `arrange.grab.*`
  in the mode; closes a menu, clears the tooltip), `bar_carry_motion` (a middle press waits 6 px),
  `bar_carry_release` (no move: the piece's own middle action; else `BarMove::Place(item, part,
  after)` or `Off`, through `App::arrange_bar`). Leave/Motion/Release on the carrying bar go
  there first (`bar_carrying`); the implicit grab keeps motion coming off the surface.
  `BarSurface.placed` is filled by `render_bar` (new `arrange` and `placed` arguments).
- `settings::BarMove::Place` (tested: after an item, at a part's start, `None` when unchanged).
  Settings → Bar: a row "On the bar itself" with Arrange / Done (`Settings.arranging`, `Pick`).
- `msg bar arrange [on|off]` (`Request::ArrangeBar`, ipc test). Snapshot: `--query arrange`,
  `arrange:ITEM@X`, `carry:ITEM@X` (no mode), `…@X!` (pulled off).

Verified: 104 tests (`bar::arrange_tests`: a drop goes to the nearest gap, an empty part still
takes an item); bar snapshots of the mode, carrying across parts and off; nested niri: `msg bar
arrange`, `off`, `on` logged, no errors. **Not verified (needs the user)**: real drags (middle
and left in the mode), the mark following, a drop writing the layout, the middle click on a
tray app still working, Done by click, the cursor shapes.

### Less memory and CPU, round two (2026-11-23, the user: "optimize this code so that it uses
less memory and cpu")

Measured first on the user's shell (ten birds then, five by the time of the A/B): 43 MB RSS
(16.8 MB of it the binary's pages, 10 MB heap, 5 MB shm), 5.4 % CPU, all on the Wayland thread.
A temporary probe (timings round dispatch, flush, the pets' step, render_panel, present;
removed after) showed the pets' drawing was nearly all of it: ~0.17 ms a pet frame, of which
~0.12 ms painting and composing (tiny-skia filling the animal's shapes), ~0.01 ms present.

- **Each pet on its own clock** (`step_pets`): it was one timer stepping and drawing every pet
  at the busiest one's rate (one flying bird → all ten drew 30 times a second; a rolling ball →
  60). Now a pet steps when its own `delay` is due, up to a third early so nearly-due pets go
  together (wake-ups stayed ~60/s with five birds, as before); the props have their own clock
  (`App::props_stepped`).
- **Painted only where it is** (`pet::tighten`, tested): the pet's piece is cut to what its
  prims cover (shapes, lines, rects, text generously), so only that corner of the 240×180
  surface is painted, composed and sent.
- **draw_pet** returns before any work when no frame is wanted (it read the config's pet list
  and made the coat first).
- **Frame pacing** (`Pet::delay`): 33 ms only going into a new pose, turning or moving; 50 ms
  for a gesture, 66 ms for the last of a settling, 83/200/500 once settled (grooming and eating
  keep 83).
- **Fonts**: the four embedded fonts were copied into the heap (`load_font_data(to_vec())`,
  ~4.5 MB); now `load_font_source(Source::Binary(Arc::new(&'static)))`.
- Tried and left: fat LTO with one codegen unit (.text 11.8 → 10.5 MB, build 45 s → 3 min 40 s;
  little of the binary is resident, kept thin); caching pet frames (a moving pet never repeats a
  picture: 120 different in 120 frames walking; making it repeat would bring back the looping,
  mechanical look the user had just asked to lose).

A/B in nested niri, the user's config (five birds, sounds off), 30 s after 15 s to settle:
CPU 3.2 → 1.8 % and 4.0 → 2.3 % (birds awake), 0.53 → 0.57 % (birds asleep: the nested seat
had gone idle); RSS 34.7 → 24.6 MB, anon 11.4 → 5.2 MB, shm 18.9 → 15.1 MB (nested shm is
inflated by the wallpaper waiting for frames). Their real screen after the restart (five
birds, a minute in): 27.3 MB RSS (6.2 anon, 19.1 file, 2.1 shm), 2.2 % CPU; before, with ten
birds, 43 MB (15.7 anon, 21.6 file, 5.2 shm) and 5.4 %, so part of that drop is half the birds.

### Your day, apart from the calendar (2026-11-23, the user: "make it separate instead of adding
it in calendar")

- A bar module `day` (`bar.rs`): the `checklist` icon in the tools' tint and the number of open
  tasks (none: just the icon), tooltip "Your day · N things to do", click `ToggleDay`. In the
  default `center` after the clock; added to the user's own config the same way (their
  `[layout] center` lists the modules, so a new default wouldn't reach it).
- The clock's click opens the calendar menu again (it opened the day panel; no right click now).
- The day panel no longer has the month (`popups::day`: today, timers, to-do, notes).
- The count needs the tasks before the panel was ever opened: `tick` sends `DayLoad` once
  (`App::day_asked`) when a bar has the module; `day_changed` redraws the bars.
- Settings → Bar → What it shows → "Your day" (`settings::day_button`: in after the clock in
  whichever part of the bar holds it, out from wherever it is; tested).

Verified: 99 tests; snapshots of the bar (hovered: "Your day · 2 things to do") and the panel
with a scratch todo.md. **Not verified (needs the user)**: clicks.

### Settings, regrouped (2026-11-23, the user: "fix the user experience of all the settings")

Audit first (every page by snapshot at width 2400): flat cards of up to 19 alike rows, the bar's
layout on Look, rows that do nothing in the state you're in, the same description on every app
row, empty fields saying "Not set", vague labels ("Size", "Icons", "Widgets").

- **Groups**: `Control::Section` rows (`section(title, about)`) start a new card under a small
  spaced-capital title in the accent and an optional line under it (`close` in `build` inserts
  each card behind its rows; dividers only between rows of one card; `max_scroll` from the last
  card). Search skips them and says where a row is ("Bar › Corners · …").
- **Pages**: Look = Colours, Frosted glass (all seven blur switches, the widgets' too), Your
  apps' colours. Bar = Layout (style, edge, size, icon set, workspaces: moved from Look), What it
  shows, Clock (the date choices drawn as today), Corners, Day panel. Wallpaper = Picture,
  Changing, Moving wallpapers, Other. Desktop = Widgets (arrange + on/off), Their look, then
  Sticky note / Photo frame / What's playing only while that widget is shown. Dock = the switch,
  Behaviour, Look, Apps. Pets = gallery…, All of them. Night light, Lock (+ the fingerprint
  switch, which had no row), Notifications (Pop-ups, Battery warnings, Apps: one explanation for
  all), Weather, Timers (Focus rounds).
- **Only what applies**: night light's warmth unless off, its hours only on a schedule; animation
  length unless "none"; the live wallpaper knobs only while they play; everything but the switch
  when the shell doesn't draw the wallpaper (or the dock is off, or the weather is); the hide
  delay only when hiding.
- `Control::Text(value, placeholder)`: empty shows what's used instead (~/Pictures,
  ~/Documents/Asterism, "Your time zone's city"). No page is lit in the sidebar while searching.

Verified: tests `rows_that_do_nothing_are_left_out`, `search_finds_settings_and_says_where_they_are`;
snapshots of all eleven pages, a narrow window (760) and a search. **Not verified (needs the
user)**: by pointer.

### Livelier pets and a Pets page (2026-11-23, the user: "the pets seem too mechanical… and the
user experience is bad while adding the pets in settings")

- **Motion** (`pet/mod.rs`): walks ease in and out (`speed` toward the trip's pace with
  `speed_up`, braking so it stops on its mark; each trip ±15 % pace, `trip_pace`); turning round
  slows it and is drawn through a narrow "facing you" (`turn` follows `facing` in 0.2 s; the
  frame's `f` = sign × (0.22 + 0.78 |turn|)); longer walks pause now and then to look about or
  sniff (`pause`, posed as Stand); arriving, a look about half the time. Gestures (`Gesture`,
  `Doing`: look back, look up, sniff, ear flick, tail flick, weight shift, head tilt) every
  1.5–6 s while still, eased in/held/out, offsets on the target pose (smaller for the bird).
  Into a new pose (rig distance > 1.5) the parts move at their own rates (`draw::Rates`: head
  13, body 8, tail 4.5); small movements settle evenly (11) so a still pet still stops
  repainting. Tail sway is two incommensurate swings, not one sine. Walking head steadier and
  lagging the body. Strolls are mostly nearby (80–420 px), a quarter across the screen. Frames
  every 33 ms whenever anything moves (gesture, turn, pose on its way, walking: was 50 ms), the
  calm 83/200 ms only once settled.
- **Settings → Pets** (page 5, `PETS_PAGE`; the pages after it moved up one; icon `paw`, new in
  all three packs): `Control::Gallery(Vec<Tile>)` (pictures in wrapping lines under the label,
  `TILE` 124×140; a tile: portrait or icon, name, word under it, lit ring, a × `remove`).
  "Your pets" (each pet drawn by `Pet::portrait`, sitting, in its coat; click selects, ×
  `PetAway`; a + tile), then for the chosen pet "Animal" (pills) and "Coat" (a gallery of the
  coats drawn), or when adding "Add which animal?" (the six drawn; `PetAdd` selects the new
  one); sounds, volume, size, a bed button. State `Settings.pet: PetPick { selected, adding }`
  (`Action::SettingsPet`), passed to `rows`/`search`. Desktop has a "Pets → Choose" row; the
  pet's menu "Its coat, sounds, size…" (`Action::PetSettings(slot)`). Snapshot `--panel
  settings --query pets:N|pets:add`. `Chance::new` is no longer test-only (portraits).

Verified: 96 tests (`walks_ease_in_and_out_and_turns_take_a_moment`,
`a_still_pet_moves_a_little_now_and_then`; the calm-frames test still holds with gestures held
off); `frame_cost`: 0.05–0.26 ms a frame (bird–tiger); snapshots of the Pets page (a pet
chosen with its coats, and adding). **Not verified (needs the user)**: how the motion looks on
their screen; the page by pointer.

### Any number of pets; panda, tiger, lion (2026-11-23, the user: "add pets without any count…
and add any other animals like panda, tiger, lion too")

- **Config**: `[pet] pets` (`Option<Vec<String>>`), each "animal" or "animal:coat"; absent →
  the older `animal`/`coat` + `friend`/`friend_coat` (`PetSettings::entries()`, which every
  reader uses; `config::pet_entry` splits one). Any write goes to `pets` (`App::write_pets`),
  after which the old keys are ignored (left in the file). The user's config still has the old
  two keys (cat + fox) until they first change a pet.
- **App** (`app/pet.rs`): `Slot` = usize, the place in the list. `sync_pet` asks the pure
  `pet::match_pets(shown, wanted)` (tested) what becomes of each pet on screen: same place and
  animal, then the same animal elsewhere (one before it removed), then the same place as
  another animal ("Another animal"), else it goes; leftovers are made, spread along the floor
  by the golden ratio. `pet_region` sizes the input region to the animal. `pet_action(slot,
  next)` rewrites that entry or removes it; `pet_add(entry)` appends (empty: an animal not out
  yet, else the next after the last). Menu key `pet.N` (the menu says "Your panda", and has
  *Another pet*); `Action::PetNext/PetAway(usize)`, `PetAdd(String)`.
- **msg**: `pet add [ANIMAL[:COAT]]`, `pet N next|away` (N from 1); `pet friend …` = `pet 2 …`.
- **Settings**: (replaced the same day by the Pets page, above.) Choices write the whole list
  with one entry changed (`Value::List`).
- **Animals** (`pet/mod.rs` `Species::{Panda, Tiger, Lion}`, `ALL`, `title`, `scale` (bird
  1.35, the three 1.25), `pace` (panda 0.7)); poses: the big cats' tails hang with the end up,
  heavy animals hold the head lower. Words and voices: tiger roars/chuffs/growls, lion
  roars/chuffs/growls, panda bleats (growls when complaining).
- **Drawing** (`pet/draw.rs`): `Build` per animal (round or pointed ears, `Tail` Thin/Brush/
  Tuft/Stub, heft, skull, whiskers, slit pupils); `Pattern::Stripes` (body, legs, brow, cheeks,
  tail rings, black tip), `Pattern::Panda` (dark legs, shoulders, ears, eye patches), `Coat.mane`
  (a shaggy ring behind the head). Round ears are drawn in front of the skull (a panda's black
  ears hid behind it on a dark wallpaper). Coats: panda giant/brown, tiger bengal/white, lion
  lion/lioness, all + wallpaper.
- **Voices** (`pet/sound.rs`): `Roar` (low, rough, swelling), `Growl` (82–90 Hz, 18 Hz rattle),
  `Chuff` (2–3 breathy puffs), `Bleat` (nasal "eh", 9 Hz waver). Not listened to by anyone yet.

Verified: 94 tests (`pets_keep_themselves_as_the_list_changes`; the sleep, stay-on-screen and
every-pose-every-coat tests and every voice now run for all six; ipc `pet add`, `pet 7 next`);
snapshots of every pose of the three in each coat, and Settings (search "pet") with four pets;
nested niri with sounds off: 3 pets → `msg pet add` ×4 → 7 surfaces, `add` (none named) → 8,
`pet 2 away` → 7 with the rest kept, `pet 1 next` cat → fox; the list written each time; no
errors; ~37 MB with seven; CPU about 1.5 % of a core per pet awake. **Not verified (needs the
user)**: hearing the new voices, the menus by pointer (Another pet, Remove in Settings), many
pets on their visible screen.

### Free widget resizing (2026-11-23, the user: "resize freely instead of zooming with scroll")

- **Model**: `Place` gained `size: Option<(w, h)>`, the box in logical px (saved as
  `[x, y, scale, w, h]`; older `[x, y]`/`[x, y, scale]` still read, `scale` stays for them).
  `widgets::fit_box(natural, size)`: the scale is the largest at which the widget as built fits
  the box (no limits: the user asked for none, after first meeting 60–200 %), and the rest is
  room it lays itself out in. SMALLEST/BIGGEST now only bound old files' scales. So widening gives
  room, only growing both ways makes words bigger. `arrange` builds each widget once with no
  room (its natural size), then again in the room when it has a box (requests from the second
  build are dropped), and reports `Fit { natural, scale }` per kind (`App::widget_fits`, used
  for the blur radius and to start a resize).
- **Builders take `room`** (`build(kind, v, room)`, `placeholder(…, room)`; never smaller than
  as built, `grow`): weather centres today, and once tall enough lists the days ahead along
  the foot; media keeps the song at the top (centred with no words) and the words at the foot;
  visualizer and photos fill; the note wraps to the width and shows as many lines as fit;
  calendar rows share the height; system rows too. The clock (`fills` false) only zooms.
- **Rounded pictures now cover their shape** (render/mod.rs, `Prim::Image` with radius > 0):
  scaled to fill and cut, not stretched, so a resized photo frame keeps the picture's
  proportions. Square ones (album art, icons) look the same as before.
- **Editor**: `widgets::handles(kind)` (n, s, w, e, nw, sw, se; the ne corner is the ×'s; the
  clock only corners; edge none) as `edit.size.KIND.DIR` pieces (blocks, no action) on the
  widget's surface (`group_of`); on the lit frame, short accent bars mid-side and dots on the
  corner curves; while resizing, a "W × H" pill under the frame. Cursors: Ns/Ew/Nwse/Nesw.
- **Drag** (`app/desk.rs`): a press on a handle makes `WidgetDrag.resize = Some(Resize { way,
  press, from })`; `move_widget` → `resized()` (pure, tested): pulled edges move by the
  pointer's motion in 8 px steps, the far edges stay, from `LEAST_SIDE` (32 px, so the handles
  can still be caught) to the whole screen; the clock keeps its shape (the mean of both pulls).
  `arrange` keeps widgets 16 px in only while they fit that (then up to the edges); the
  editor's frame radius and side handles shrink for tiny widgets. Saved on release like a move.
  The wheel no longer resizes (STEP gone).
- Docs: README (arranging widgets), config.example.toml.

Verified: 93 tests (new: `a_resized_place_keeps_its_box`, `a_box_gives_room_before_it_makes_
things_bigger`, `handles_say_which_way_they_pull`, desk `a_handle_pulls_its_own_edges`,
`the_clock_keeps_its_shape`); snapshots with boxes in a scratch widgets.json (wide weather,
tall weather with four days ahead, a portrait photo frame cropped not squashed, wide/short
system, the lit frame's handles); nested niri: `msg widgets edit` maps the dim, strip and four
widget surfaces with their handles, `done` puts them back, no errors. **Not verified (needs
the user)**: dragging the handles for real (cursor shapes, the surface following while it
grows, left/top handles keeping the far edge still), the result after Done.
`cargo clippy` shows one warning, in appcolors.rs (a needless range loop), already there
before this round.

### Blur behind the control centre and notifications (2026-11-22, the user asked "too")

`[blur] control`, `notifications` (false), Settings → Look. `Theme::frosted()` (field
`frosted`): `card_deep` at 0.7 and `draw_card` without its shadows (they'd show through as a
dark rim). The painter's piece hash now includes `card_deep.key()`, so a card redraws when it
turns frosted (it also keeps cards from going stale on a palette change). `blur::card_rows`
turns every `Prim::Card` in a set of pieces into rounded rows: the Control and Toasts panels
(`panel_blur`), and the menu popup when it's the notification centre (`PopupSurface.blur`,
first field, so it drops before the popup; rows offset by `POPUP_MARGIN`, a commit when only
the blur changed). draw_panel/draw_popup render those with the frosted theme. The framed
control centre is a `Drawer` joined to the frame: no cards, so no blur. Toasts' region is their
resting place (their short rise-in isn't followed). Verified: test
`frosted_cards_let_the_blur_through`; nested niri under `dbus-run-session` (with NIRI_SOCKET set
to the nested niri) over the fractal video: a notify-send pop-up, the control centre and the
notification centre all frosted, no shadow rim. Not seen by the user yet.

### Blur behind the dock, launcher, overview and picker (2026-11-22, the user: "add blur option
for the dock background, app menu over view and wall paper selection too"; read as the dock,
the launcher, the window overview and the wallpaper picker)

The blur code moved to `app/blur.rs`: `BlurCaps`, `bind_blur`, `Blur` (now also on every
`Panel`, declared before its role so it drops first) with `Blur::set(wl, rects, manager,
compositor, qh) -> asked` (sends only changes; the caller commits when nothing was presented),
`App::blurs(wanted)` (asked, capable, bound), `App::panel_blur(kind, pieces, w, h)`: the whole
surface for Launcher/Overview/Wallpapers, the `dock.card` piece's rounded rows (radius from
`Geometry::radius`) while its opacity > 0.5 (it fades as it slides) unless background "none".
Config `[blur] dock, launcher, overview, wallpapers` (all false), Settings → Look (four
switches). Frosted, the full-screen dims drop to `FROSTED` (0.6 of the surface colour, from
0.9/0.93/0.92), and `dock::View::frosted` draws card/flat as glass (0.62 fill) so the blur shows.
Verified: test `a_frosted_card_lets_the_blur_show`; nested niri with all on: launcher,
overview, picker over a frosted screen, the dock's glass card blurred vs not (over the fractal
video). Not seen by the user yet. Note: a nested test shell inherits `NIRI_SOCKET`, so its
overview and dock showed the user's real windows (nothing was clicked); set `NIRI_SOCKET` to the
nested socket when that matters.

### Blur behind widgets (2026-11-22, the user: "add a blur option for the widget background")

The compositor's blur, not ours: ext-background-effect-v1 (niri 26.04 has it, and
org_kde_kwin_blur). `wayland-protocols` is now a direct dependency with `staging` (same 0.32.13
already in the tree, pure Rust). `desk::bind_blur` binds the manager; `BlurCaps` records the
`capabilities` event (`App::blur_capable`, desks repainted when it changes). Each desk `Part`
has a `Blur` (the effect object, made once per surface when first wanted, destroyed in `Drop`
before the layer: it's declared before `layer`, fields drop in order) and the rectangles last
set. In `draw_desk`, with `[widgets] blur` and the capability: for every `widget.KIND` piece
with a card (`widgets::card_radius`: none for clock and edge, 18 note, 20 others, × the place's
scale), `widgets::rounded_rows` makes the rounded rect out of rows (regions are rectangles
only; like rows merged); set only when changed, with a commit even if nothing was redrawn.
Off → `set_blur_region(None)`. Hyprland: no such global as far as known, README says to use a
layerrule on `asterism-desktop`. Settings → Desktop "Blur behind widgets". Verified: test
`a_blur_region_follows_the_cards_corners`; nested niri: capability true, screenshots with blur
on (frosted cards, the corner follows the curve inside the hairline, nothing behind the clock)
and off after a live config edit. Not seen by the user yet; not tried on Hyprland.

### See-through widgets (2026-11-22, the user: "make desktop widget's background transparent")

`[widgets] opacity` (0–100, default 60; was a fixed 62 %) and `outline` (true), Settings →
Desktop "Widget background" (stepper, 10 %) and "Widget outline". `Theme::widget_opacity`,
`widget_outline`, `widget_shadow` (opacity < 0.4) beside `widget_card` (its alpha is the
opacity). `widgets::card` draws the fill only above 0 and the hairline as a stroke
(`outline()`), no longer as a rect under the fill (with a clear fill that would have filled the
card). `widgets::build` wraps `build_widget` and, when `widget_shadow`, `shadow_words` puts the
clock's soft shadow under every Text/Marquee not already shadowed. The note's paper is
0.92 × opacity/0.6 (capped at 0.92), with a hairline once it's under 0.3. Verified: test
`widget_cards_can_be_see_through`; snapshots at 60, 20 and 0 % on street2.gif (cards gone at 0,
words shadowed, hairlines kept). Not seen by the user yet.

### Live wallpapers (2026-11-22, the user: "add support for live wallpaper"; picked videos and
animated GIFs, paused when covered, on battery, and when locked or idle)

- **What**: `[wallpaper] image` (or a pick in the changer) ending in mp4/webm/mkv/mov/m4v/avi/ogv
  or gif plays (`live::is_live`). The changer lists them (`wallpapers::KINDS` + videos) with a
  small play badge; thumbnails, the palette and the still painted by `world::render` all come
  from the first frame (`images::still`: ffmpeg for a video, never read whole; GIFs by magic in
  `images::decode`).
- **Playing** (`live.rs`): `Player::start` spawns the thread (and for a video `ffmpeg -hwaccel
  auto -threads 1 -stream_loop -1 … -vf fps,scale+crop|pad,format=bgra -f rawvideo -`, with
  PDEATHSIG). The thread waits for an ask (which hands back the last frame's Vec: one buffer
  circulates), reads/composes the next frame, waits for its time (on the ask channel, so a
  dropped player doesn't sleep on), and sends it through a calloop channel. Not asked → it waits,
  ffmpeg blocks on its pipe: no CPU. After a pause it goes on from now. Drop kills ffmpeg. GIFs:
  the canvas only (not every frame), disposal Keep/Background/Previous, delay ≤ 1 → 100 ms, a
  one-frame GIF stops after its frame; sent at their own size cut (cover) or widened (contain) to
  the screen's shape, shrunk to `live_scale` when bigger, nearest pixel (`layout`).
- **App** (`app/live.rs`): `sync_live` (from `show_backdrop`, `sync_backdrops`, the tick, the
  idle watch) starts a player for a shown backdrop whose job image is playable, restarts on a
  new `Spec` (size, fit, fps, scale, background), stops otherwise. `step_live` (in `flush`) asks
  when the frame callback came and nothing holds (`live_held`: lock running, `live_away` from
  its own ext-idle notification of `live_idle` minutes, on battery without `live_battery`); held
  60 s → `live_spec` None → put away (ffmpeg and buffers go), restarted from the start when
  released. `live_frame` presents (`present_frame`: whole frame into the surface's own pool,
  two buffers, viewporter destination = the screen). `release_backdrops` leaves a playing
  backdrop's buffers alone. A change of picture starts from the frame on screen
  (`Player::last_picture` replaces the repainted first frame).
- **Covered**: nothing of its own; niri throttles frame callbacks for hidden surfaces to about
  one a second (seen: 16 frames in ~25 s with the nested window off screen), so the player is
  asked that often. With the user's `default-column-width 0.9` the wallpaper is rarely fully
  covered, so expect it to play beside windows.
- Config `[wallpaper] live (true), live_fps (30), live_scale (50 %), live_battery (false),
  live_idle (5 min)`, Settings → Wallpaper has all five; excluded from `world::key`.

Verified: 84 tests (5 new in `live`, the listing test with gif/MP4); snapshots of a video's and
a GIF's still and of the picker (thumbnails + badge); nested niri: on battery → held, put away
after 60 s, ffmpeg gone; `live_battery = true` → a test video plays at 856×514, `msg wallpaper
set` to a GIF → video put away (ffmpeg gone), fade, the GIF plays (screenshot: advanced frames,
colours right); the user's `street2.gif` (1920×1080, 28 frames) first panicked the shell (the
64-byte rounding above), fixed, then played at 856×514, test shell 56 MB (74 before shrinking
big GIFs). ffmpeg costs measured outside the shell (see Code conventions). **Not verified**:
the frame rate and CPU on a visible screen (the nested window was off screen), how a video
looks at 50 % on their screen, the lock and idle holds live (logic shared with the battery
hold, which was seen).

### The dock (2026-11-22, the user: "add new dock feature"; picked auto-hide, pinned + running,
apps button, drag to reorder, magnify, and "Trash/recent", read as a trash can, recent left out)

- **Surface** (`app/dock.rs`): `PanelKind::Dock`, namespace `asterism-dock`, Layer::Top,
  anchored to its one edge only (so the compositor centres it; see Position below), exclusive
  zone 0 (inside a bar on the same edge) or the card's depth when always out, keyboard none,
  sized to the card + room for names (`dock::surface_size`; `set_size` again from
  `dock_pieces` when apps come or go). One dock, on the working output (`sync_dock` from
  tick/reload). Input region (`dock_region`, also after each configure): the card and the room
  icons grow into while out; a 2 px strip on the screen's edge, card-long, while in.
- **Up/down**: Enter → up (`CountTrash`, desktop files re-read at most every 2 min via
  `Command::LoadApps` → `Update::Apps` → `model.apps`); Leave → down after 450 ms
  (generation-checked) unless busy (inside, a press, a carry, its menu open: `desk_menu.widget`
  starts with "dock:"); `msg dock [show|hide]` (up for 3 s). Hidden, `dock::build` returns no
  pieces, so nothing is sent.
- **Pointer** (`dock_pointer`, before the generic routing; the rest — hover, middle and right
  clicks — goes through the usual panel path): a left press on `dock.app.*` waits; release =
  `DockClick` (launch, focus, or the app's next window: `dock::click`), moving > 6 px = carry
  (`DockState.carry` by key; `dock::hole` against the still layout); drop rewrites `[dock]
  pinned` through `set_setting` (`dock::repin`). An open app keeps its place (a `Slot::Hole`)
  until over the pinned group.
- **Menu**: `Action::DockMenu` opens the desktop menu (`open_desk_menu`) with widget
  `dock:KEY` over the icon; `popups::dock` lists windows (`FocusWindow`), New window/Open,
  pin/unpin, Close (all); for `@trash`: Open, Empty (armed: `dock:@trash!`, `DockTrashArm`).
- **Trash** (`dock.rs`): counts `~/.local/share/Trash/files`; opens with `gio open trash:///`
  (else xdg-open the folder); empties with `gio trash --empty` (else removes files/info by
  hand, never following links) on the services thread. New icons `trash`, `trash-full`.
- Launching: the desktop entry's Exec (`clean_exec`, terminal wrap) through `spawn_app`; a pin
  without an entry runs as a plain command name if it's on PATH, else a notification.
- Closing the launcher keeps the dock's icons (they were being dropped with the grid's).
- Config `[dock] enabled (true), pinned ([]), autohide (true), hide_delay (450 ms), running
  (true), size (44), magnify, launcher, trash (true)`.
- **Its look** (2026-11-22, the user: "add some design options, like not rounded border"):
  `corners` rounded (the theme's 16) | small (6) | square | pill (half the card; the pad grows
  so icons clear the round ends), `background` card (`Prim::Card`) | flat (hairline + fill, no
  shadow) | glass (fill at 62 %) | none, `attached` (foot 0; the card runs on past the screen's
  edge by its radius so the lower corners go out of sight), `indicator` dots | line | none,
  `separators`. All in `Geometry::of(&DockSettings)` (was `new(size)`), `Geometry::radius`,
  `slots` and `build`; Settings → Dock groups behaviour, then look, then the apps. Checked by
  snapshots of five combinations on the user's config; test `the_look_changes_the_measures`.
- **Position** (2026-11-22, the user: "add position like top, bottom, left, right"): `[dock]
  position`. Everything in `dock.rs` is laid out as if on the bottom edge — `a` along, `c`
  across from the inner side — and a `Frame { edge, thick }` maps rectangles (and points back,
  for carrying) onto the real edge, for the surface and inside each piece (`piece_frame`);
  squares stay squares, text is only placed, never turned. So icons grow away from every edge,
  the windows' marks sit between icon and edge, names go on the inner side (beside the icon on
  the left/right, cut to `TIP_MAX` 200 px, which is the room kept there), separators turn.
  `Geometry::along/thick/frame`; `surface_size` swaps for upright docks. App side: anchored to
  that one edge (the compositor centres it in the room the bar leaves), the input region and
  strip through the frame, carry positions turned to (a, c), the menu on the card's inner side;
  a new edge closes and reopens the surface (`DockState.edge`). Snapshot: `--panel dock --query
  sample,APP,left`. Tests `frames_put_the_dock_on_its_edge`, `an_upright_dock_is_tall`. Nested
  niri: bottom → left (always out) live, one surface, a half-width tile 832 → 798 px; right and
  top with `msg dock` up and down; screenshots of left, right and top looked right.
- **Settings → Dock** (page 4, between Desktop and Night light; `settings::dock_rows`; the later
  pages moved up one): every option, then each app on the dock with a Pin/Unpin button
  (`Action::DockPin`, keyless rows).
- **Always up** (`autohide = false`): shown from the start, exclusive zone card + foot (68 px at
  44) so windows tile above it, set again on reload (`sync_dock` updates the zone and shows or
  hides); `msg dock` does nothing then. `running = false` keeps only the pinned
  (`App::dock_items`).
- **Design, cleaned up (the user: "cleanup the dock design")**: the apps button and the trash
  are glyphs in the icons' tint (no filled disc, no tile); apps without a picture get a quiet
  hairline-edged tile with a soft initial; a state layer (text colour at 7 %, 11 % held) behind
  the pointed-at icon, growing with it; a pressed icon dips to 92 %; separators are half-height
  hairlines; dots 3 px, the focused app's a 10 px accent pill; the name is the bar's tooltip
  pill (`container_highest`, text − 1) just over the grown icon; card = icon + 16 (6 above,
  dots, 3 under), cells icon + 10. Fixed on the way: with nothing hovered, a separator counted
  as hovered (its key and the hover were both None), so its neighbours were grown at rest
  (tested now).

Installed and restarted on the user's screen (2026-11-22): the `asterism-dock` layer mapped;
39 MB RSS a minute after the restart with the fox out (15.7 MB anon, 21.6 MB file, 2.1 MB shm;
about 34 MB before the dock, so up to ~5 MB is the app list and dock icons, not yet re-measured
after settling).

Verified (design and settings round): 76 tests (the build test now checks nothing grows at
rest); snapshots of the new look with the user's wallpaper and of Settings → Dock; nested niri:
`autohide = false` written live → the dock up and a window's tile 1080 → 1012 px tall, back to
`true` → down after the delay and the tile 1080 again.

Verified (first round): 76 tests (7 new in `dock`, `ipc` dock parsing); snapshots of the dock (plain,
magnified with its name, carrying, the trash) and its menus; nested niri: `asterism-dock` maps
on Top with keyboard none, `msg dock show` / toggle / auto-down after 3 s (debug log "dock
up/down"), a new window's app joins with the focused pill and the surface widens. **Not
verified (needs the user)**: revealing by touching the bottom edge, hover magnify and names,
clicks (focus, cycle, launch, middle click), the right-click menus, dragging to reorder / pin /
unpin, the trash's open and empty.

### Temperature gauge (2026-11-22, the user: "add the temperature gauge in the bar")

The `temperature` resource was a sun icon and a number, off by default. Now it's a ring like
CPU and memory (`bar.rs` `resources`, one branch for all three): filled from 30 °C to 100 °C,
the warning colour past 85 °C, a new `thermometer` icon in all three packs (hand-drawn, matched
to the outline weight), tooltip "Processor temperature · N °C", click opens the dashboard.
On by default (`cpu, memory, temperature, network`); Settings → Bar → "Temperature gauge"
(`settings::resource`, keeps the resources in their usual order). Hidden when no sensor reads.
The user's sensor is k10temp. Verified: snapshot (hover), 69 tests.

### The day panel (2026-11-21, the user: "proceed with the day panel")

A card **centred under the bar** (under the clock, where it usually sits; first built on the
left, moved to the middle at the user's request the same day) (`PanelKind::Day`, namespace
`asterism-day`, full-output Top layer, exclusive zone 0, Exclusive keyboard, a click beside the
card or Esc closes it; framed: hung from the bar like a menu, `card(…, 1)` (4 with the bar at
the bottom), not stretched; with the bar at the bottom it sits just above it).
(Since 2026-11-23 it opens from its own bar button, and the clock opens the calendar; see "Your
day, apart from the calendar".) Opened from a click on the clock (its right click kept the calendar menu), a new top-left hot
corner (`corner.day`, `[day] corner`, default on), `msg day [open|close]`. Opening it closes
menus, the control centre and the launcher; opening the control centre closes it.

- Built by `popups::day` (`DAY_WIDTH` 380): weekday big + date and ISO week; `calendar()` (its
  `Action::Month` goes to `App::day_state` when no menu is open); timers (running focus /
  countdown with `big_time` + Pause/Stop, else Focus / 5 / 10 / 25 min buttons through
  `Action::Timer`); to-do (rows `day.task.N` → `DayToggle`, × `DayRemove`, "Clear done"
  `DayClearDone`, at most 8 shown then "N more in todo.md", an "Add a task" field
  `DayFocus(1)`); notes (`DayFocus(2)`, wrapped, the last lines when long, a caret); where the
  files are.
- Typing (`app/day.rs` `day_key`): `State.day_field` (0 none, 1 task, 2 notes) and
  `day_typed`; Enter adds a task / a newline in notes; Backspace, Ctrl+Backspace (clear / a
  word); Tab switches; Esc lets go of a field, then closes; a letter with no field starts a
  task.
- Files (`day.rs`): `[day] folder` (empty → ~/Documents/Asterism), `todo.md` as a Markdown
  checklist (reads `- [ ]`, `- [x]`/`[X]`, `*`, plain `- item`; writes `# To do` + boxes) and
  `notes.md`. `Command::DayLoad` on every opening (skipped while one of our changes is still
  unsaved: ours is newer) → `Update::Day`; `Command::DaySave` 1 s after the last change
  (`App::day_dirty`, checked in `tick`) and on close; nothing is written before the files were
  read once (`Day::loaded`), so an early key can't empty them. Both on the services thread
  (`spawn_blocking`).
- The panel redraws on every model update and timer tick (`redraw_day`).
- Settings → Bar: "Day panel corner" and "To-do and notes folder".

Verified: 69 tests (3 new in `day`); snapshots (`--panel day`, `--query typing|notes`); nested
niri with `[day] folder` in scratch: `msg day open` maps `asterism-day` (Top, exclusive
keyboard), `msg day` toggles, `close` closes; the panel showed the scratch todo.md (one open,
one done) and wrote nothing without a change. **Not verified (needs the user)**: clicking the
clock and the top-left corner, ticking/removing/adding by pointer and keys, writing notes, the
save landing in ~/Documents/Asterism.

### Pet round three and small everyday things (2026-11-21, the user: "proceed with the pet first
and small and useful everyday option")

- **Cheaper pet frames**: calm acts (Sit, Loaf, Lie, Sleep, Stand, no music) draw from
  `Pet::frame_clock`, stepped 6/s (4/s asleep); the rig snaps to its target once within 0.08
  (`Rig::distance`); `look` in tenths. Unchanged frames hash the same, so `render_panel` sends
  nothing. Test: a loafing cat repeats ≥ 20 of 30 frames at 50 fps (blinks excluded: they're
  real changes).
- **A second pet** (`[pet] friend`, `friend_coat`): `App::pets: Vec<PetSurface>` with a `slot`
  (0 animal, 1 friend); `pet_world(index)` gives each the others as `World::friends`
  (`Friend { x, act, facing, species }`). Behaviour: in `choose`, 30% when a friend's about: walk
  over and sit (40% a hello), or a chase (run at it), or lie down by it when it sleeps
  (`Pet::after`: what to do on arrival). In `live`: a friend running at it within 170 px → it
  runs off (cornered: back past). Menus per pet: "pet" / "pet.friend" → `PetNext(slot)`,
  `PetAway(slot)`.
- **Bed and yarn**: props now on Layer::Top (pets on Overlay, so always in front). Bed:
  `[pet] bed` in thousandths of the width (-1 none; Int so `settings::Value` can write it),
  `Action::PetBed(bool)`, the menu toggles it; pets walk to it to nap and when you're away.
  Yarn: a softer toy (more friction, 0.7 of the kick, a small hop), a trailing thread.
  `msg pet feed|play|yarn|bed|nobed|next|away`, `pet friend next|away`.
- **Workspace peek** (`app/peek.rs`, `cards::peek`): hovering a `page.{id}` piece 350 ms opens a
  small Overlay surface under it (exclusive zone 0, margin 22, empty input region) with
  `overview::layout` of that workspace's windows and their icons; any other hover closes it;
  redrawn on every update while open. Only for workspaces with windows. `--panel peek [--query
  N]`.
- **Bluetooth battery**: was already read (Battery1) and shown (menu, bar value); added each
  device's charge to the bar tooltip and a one-time notification at ≤ 15% (`App::bt_warned`,
  reset above 25%). BlueZ is off on the user's machine: untested live.
- **VPN** (`network.rs` `saved_vpns`, cached, re-read every 60 s; `Network::vpns` with
  active/connecting from the active connections' Uuid and State; `Command::SetVpn(path, on)` →
  `ActivateConnection` / `DeactivateConnection`): a switch per VPN in the network menu, a tile in
  the control centre. Verified reading the user's saved "client" VPN (off); **never switched it**.
- **Settings search**: `Settings::query`, a field in the sidebar; typing (not into a value) goes
  there, Backspace/Esc; `settings::search` matches label, description and page name (all words),
  rows keep working and say their page. `--panel settings --query search:WORDS`.
- **Text off the screen** (`capture::screen_text`, `Command::ScreenText`, `msg screen-text`, a row
  in the capture menu): slurp → grim → tesseract through a pipe → wl-copy, a notification with
  what was found. None of slurp/grim/tesseract is installed on the user's machine: the menu says
  so instead; untested.

Verified: 66 tests; snapshots (settings search, the control centre with the VPN tile, the peek
card with demo windows); nested niri with the fox and a cat: both pet surfaces, bed and yarn on
the Top layer, both pets batting the yarn (7 kicks each) then bored, 32.5 MB. **Not verified**:
the peek by real hover, the pets' friendship by eye (chase, napping together), the bed nap.

### Dragging the pet sent it to the top (2026-11-21, fixed)

The user picked up the pet and it flew to the top of the screen. Cause: during a drag the
pointer was read from the pet's own surface (local position + the margins last asked for), but
that surface moves with the drag and the compositor reports positions against where it has the
surface *now*, which lags the margins just requested; each overshoot moved it further (positive
feedback). The per-widget desk parts from the optimization round had the same bug waiting.
Fixed with `zwp_relative_pointer_v1` (sctk `RelativePointerState`, bound in `run`, one per
pointer in `new_capability`, `RelativePointerHandler` → `App::relative_motion`): the press
position is exact, the drag adds the pointer's own motion to it, clamped to the output
(`PetSurface::at`, `WidgetDrag::at`; `pet_pointer_to`, `move_widget`). Surface positions are the
fallback only when the protocol is missing. See the rule in Code conventions. **Not verified by
a script** (needs a real drag); the user restarted on it to try.

### Less memory and CPU (2026-11-21, the user asked to "use less ram and less cpu")

Measured first on the user's running shell: 79 MB RSS (37 MB shm, 20 MB anon, 21 MB file),
~3 % CPU, nearly all on the Wayland thread (the pet). The shm pool's mapping had grown to 74 MB.

- Desktop widgets: a surface per widget (see Architecture), not a full-output one (whose
  buffers were 9.2 MB each ×3, plus a full-screen `LastFrame` canvas in anon memory).
- Per-surface pools for buffers ≥ 1 MB, two buffers at most; the wallpaper lets its pool go
  after its frame; wallpaper transitions use the surface's pool (their own one is gone).
- `Painter::configure` on reload instead of a new `Painter` (which rescanned every system font).
- Widgets redraw only for updates they show; parts waiting on frames don't spin (a bug in the
  first version of the per-widget desk, found by measuring: a hidden part kept the desk dirty).
- Pet frame rates by activity (`Pet::delay`: 33/50/83/200/500 ms), 20-point ellipses.
- Caches bounded: covers ≤ 6, the photo frame keeps one thumbnail while the picker is closed,
  closing the launcher drops icons of apps with no window open.

Results, A/B in nested niri with the user's config (clock, media, visualizer, the fox): RSS 48.6
→ 31.7 MB, shm 10.8 → 1.8 MB, anon 17.5 → 10.4 MB, CPU ~3 % → 1.6 % (no pet: 0.27 % both;
arranging widgets 37 MB). A frame of the cat costs ~0.35 ms to paint (`pet::tests::frame_cost`,
opt-in). Found and fixed on the way: `present_fill` wrote 4 bytes into a 64-byte slot (a panic on
arranging, caught in the nested run). **Not yet measured**: the user's real screen after a restart.

### The pet, made lifelike (2026-11-21: "life like… like real pet… interactions, like speak like
meow for cat from time to time")

Replaces the first pet's drawing and behaviour (below; its surface, idle watch, pointer
sightings and menu stay).

- **Drawing** (`pet/draw.rs`): a `Rig` (hip, shoulder, head + tilt, four feet, tail angle/curl/
  sway, ears, eyes, mouth, tuck, ball, wing) that the behaviour lerps toward each act's pose
  (`pose()` in mod.rs; walking feet come from a 4-beat gait directly). Drawn with the new
  `Prim::Shape` (filled closed outline: ellipses, tapered capsules, triangles): torso = capsule +
  haunch + chest, legs by 2-joint IK bending back (elbow/hock), paws, a 9-segment tapering tail
  (the fox's a bushy brush) clamped to the floor unless airborne, head with ears (+inner), muzzle
  or snout, almond eyes with slit pupils that follow `look` and blink, nose, mouth/yawn,
  whiskers; tabby stripes, Siamese points, fox socks; the bird with breast, streaks, flapping
  wings (drawn 1.35× so it isn't a speck). A floor shadow. Bubble, heart, "!", z's round it.
- **Behaviour** (`pet/mod.rs`): needs energy (−1/1500 s awake, +1/90 s asleep), hunger
  (+1/7200 s), lonely (+1/900 s; petting −0.35). Acts Stand, Walk, Run, Sit, Loaf, Lie, Sleep,
  Groom, Stretch, Yawn, Crouch, Pounce, Bat, Eat, Held, Fall, Fly, Hop, Peck. Priorities in
  `live`: idle → lie → sleep; waking → Stretch → Yawn → hello; a bowl and any hunger → eat; a
  ball → run and bat (`Event::Kick`, bored after 6–10, 60 s cool); the pointer within 520 px →
  low and near: crouch-wiggle-pounce (4 s calm after), else run over and sit watching. `choose`
  by needs: tired → lie/nap, needy → walk to the middle and call, busy → zoomies, music → sit and
  sway, else weighted idle acts. Speaks (`Event::Say(voice, take)` + bubble) on its own every
  150–390 s (40–90 s when hungry or lonely), when petted (purr), woken, fed, notified (30%),
  dropped from > 260 px (complain); never twice within 3 s.
- **Sound** (`pet/sound.rs`): additive synthesis (harmonics × moving formants, breath noise,
  envelopes) at 22 050 Hz: meow (m→ee→a→ow, pitch up then down), trill (rolled 30 Hz tremble),
  purr (25 Hz pulses in two breaths), complain, yip, chirp; 3 takes each; WAVs cached in
  ~/.cache/asterism/pet; `Command::PetSound` → `pw-play --volume` (else `paplay`). Gated in
  `App::pet_event`: `[pet] sounds`, volume > 0, not do-not-disturb, not locked.
- **Interactions** (`app/pet.rs`): click = petted; press + 6 px = grab (implicit grab keeps the
  motion coming past the surface), carried, dropped (falls with gravity); right-click menu:
  Feed it, Play with a ball, Another animal, Put it away (`Action::PetFeed/PetPlay/...`, also
  `msg pet feed|play|next|away`). Props are 48 px Overlay surfaces: the bowl (kibble or seeds)
  gone 3 s after `Ate`; the ball rolls with friction, bounces off the sides, hops when batted,
  can be clicked to kick, goes 20 s after `Bored` or 2 min untouched.
- Config `[pet] animal, coat, sounds (true), volume (40), size (100)`; Settings → Desktop shows
  coat/sounds/volume/size once an animal is chosen.
- Verified: 62 tests; every pose in every coat by snapshot; the sounds written and played (at
  volume 0, so nothing was heard); nested niri with sounds off: `msg pet feed` → bowl mapped,
  the cat ate (`Ate`, a trill), the bowl went; `msg pet play` → six kicks (one backward) then
  `Bored`; ~3% CPU while active (the first pet ~1%), 49 MB. **Not verified (needs the user)**:
  how the sounds actually sound, stroking, dragging, the right-click menu, the pounce on the
  real pointer, the frame rate and CPU on their visible screen.

### The pet (2026-11-21, the user asked for "pets": over everything, a few animals, reacting
to the pointer, idle/busy, music and notifications)

`[pet] animal` = none (default) | cat | fox | bird; Settings → Desktop → Pet; right-click menu
(the desktop menu with widget "pet": Another animal → `Action::PetNext`, Put it away →
`PetAway`, both write the config). Not a recreation of any existing pet program: drawn from the
shell's prims (ellipses as round Rects, ears/beak/tail feathers as `Prim::Area` triangles, legs
and tails as round-capped lines), coloured by roles (fox = primary, cat = soft text toward the
icon tint, bird = icon tint with primary wings), so they follow the wallpaper.

- **Surface** (`app/pet.rs`): one 96×96 Overlay layer, anchor top-left, exclusive −1, moved by
  `set_margin` each frame; input region only the body (16,30 64×58), so clicks pass through
  around it. On the working output; if that output goes, it comes back on another at a tick.
  A calloop timer steps it (`Pet::delay`: 33 ms moving, 90 ms still, 140 ms asleep) and draws
  when the frame callback has come; `render_panel` on one piece.
- **Behaviour** (`pet.rs`, pure): acts Sit, Walk, Groom, Sleep, Chase, Pounce, Fly; wanders by
  chance (`transition::Chance`), floor = screen foot (above a bottom bar), the bird's perch =
  the bar's lower edge. Idle: an idle notification of its own (60 s, `PetIdle`, apart from the
  lock's) → sleeps (the bird lands first) and wakes on resume. Busy (cpu > 0.6): runs. Music:
  bobs by the mean of the 8 lowest spectrum bands (so `watch_spectrum` also runs the capture
  while a pet is out and music plays). Notifications (`toast`) → "!" and a look right for 2 s.
  Pointer: `saw_pointer` from motion over backdrops, desks, bars (bar y converted to the output)
  and the pet; counts for 1.5 s; chased within 700 px; a pounce when it's near and low, then 3 s
  calm. Click → heart (solid, grows and shrinks: overlapping see-through shapes showed seams).
- Verified: 4 tests; poses by snapshot (`--panel pet`); nested niri: the layer maps on Overlay
  with no keyboard, the cat walks the foot of the screen in the wallpaper's colours, the idle
  notice comes after 60 s (debug log), ~1% CPU. **Not verified (needs the user)**: clicking and
  right-clicking it, chasing the real pointer, the bird on a real bar, bobbing to real music,
  how big it feels on their screen (96 px; a size setting could follow).

### Icons and widgets in the wallpaper's colours (2026-11-21, the user asked)

The scheme already followed the wallpaper, but bar icons and widget text were drawn in
`color_text` (a near-white), so it hardly showed. Now `Theme` has `icon_tints: [Rgba; 3]`
(`icon_tint(Icons::{Status, Machine, Tools})`), `widget_strong`, `widget_soft`, `widget_card`,
all derived in `Theme::with_palette` from `[colors] bar_icons` = tinted (default; text mixed
72% toward primary) | accent (primary; then `lit` becomes tertiary so a tool that's on still
stands out) | colourful (primary / text→secondary / text→tertiary per group) | plain, and
`[colors] widgets` = tinted (default) | plain. The key is `bar_icons`, not `icons`: top-level
`icons` is the icon set (a sed in testing once rewrote both). `Palette` gained `secondary`.
`bar.rs` uses `icon_tint` for every icon (status, tools, resources' rings' icons and arrows,
weather, music note, launcher, busy workspaces, tinted tray icons); values and the clock stay
text. Widgets: big clock, headings, titles, row names, placeholder icons → strong; dates and
weekday names → soft; cards → `widget_card` (surface toward primary_container). Fixed on the
way: `repaint_everything` (a new palette) didn't repaint the desks, so widgets kept old colours
until the next minute. Settings → Look has both. Verified: test, snapshots of the bar in all
four modes and two wallpapers' desktops (amber → golden, city lights → peach). Not yet seen by
the user.

### Wallpaper animations (2026-11-21, the user asked for automatic changes "with different
animation each time")

Automatic changes already existed (`[wallpaper] interval`, `rotate_wallpaper` in
`app/wallpaper.rs`; the user's own config has it at 0, i.e. off). New: every change of picture
animates. `[wallpaper] transition` = random (default; never the same kind twice in a row,
`App::last_transition`) | none | fade | wipe | circle | blinds | ink | pixels | slide, and
`transition_ms` (1200; Settings → Wallpaper has both, the choices wrapping onto lines).

How (`app/backdrop.rs`, `transition.rs`): `paint_backdrops` gives the painting thread the new
job and, when a picture is already up at the same size, the old job (`Backdrop::job`) plus one
kind picked for every output; the thread paints both at once (`thread::scope`) and makes the
kind's map (u8 per pixel: when it turns over; wipe = ramp, circle = distance, blinds = strip
delay + within, ink = two octaves of value noise stretched to 0..255, pixels = hashed squares;
fade and slide need none). `painted` starts a `Change` (old, new, map, its own `SlotPool` so the
memory goes after); `step_changes` (first thing in `flush`) composes the eased frame into
`surf.last` and presents it whenever the frame callback has come, and when time is up shows the
new picture the old one-shot way (`show_backdrop`) even with no callback (hidden desktop). The
old picture isn't kept between changes: memory measured 47 MB idle, 88 MB during, 49 MB after.
`world::key` now ignores interval, directory and the animation settings, so changing them no
longer repaints (or animates).

Verified: 51 tests; snapshots of six kinds at 45% (`--panel transition`); nested niri: four
`msg wallpaper next` gave ink, pixels, wipe, fade, each ended on time and freed its memory;
painting both pictures takes 250–450 ms at 1712×1148. A frame at 1920×1200 costs 2–6 ms
(`frame_cost`). **Not verified**: the frame rate on screen. The nested niri window was off
screen in the user's scrolling layout, so it got almost no frame callbacks (3–4 frames per
change); on a visible desktop the callbacks come at refresh rate. The user should watch one.

### Desktop, round two (2026-11-21): the user picked these from the ETEA/caelestia comparison

How each works, where it lives, and how it was checked:

- **The desktop's right-click menu** (`PanelKind::DeskMenu`, `desk::open_desk_menu`,
  `popups::desktop`): a right click on the wallpaper (the backdrop surface now takes the whole
  pointer: `set_input_region(None)` in `backdrop.rs`; before, it took none) or on a widget (the
  desk handles it: `desk_pointer`) opens a full-output Overlay panel, the card at the click,
  kept on screen; a click beside it or Esc closes it (`CloseMenu` closes it too). Items: for a
  widget, Take it off / Write the note (`Action::EditNote` → Settings, Desktop page, note being
  typed) / Next picture (`Action::NextPhoto` → `App::photo_step`); then Arrange widgets, Change
  wallpaper, Another wallpaper, Settings. `open_panel_on` opens a panel on a given output.
- **Widget sizes**: places are now `widgets::Place { x, y, scale }`, saved as `[x, y, scale]`
  (old `[x, y]` files read as scale 1). `Piece::scale(k)` (ui.rs) multiplies every prim, text
  included. (The wheel resizing first done here was replaced by free resizing, 2026-11-23.)
- **Photo frame** (`"photos"`): `[widgets] photos` (empty → ~/Pictures), `photo_minutes`;
  folder listed on the services thread (`Command::ListPhotos`), pictures through the existing
  thumbnail cache (384×240); which one = (minutes / photo_minutes + photo_step) × a large prime
  mod count.
- **Sticky note** (`"note"`): `[widgets] note`, wrapped, paragraphs kept, primary_container
  colours; empty says "Right-click to write a note". Edited in Settings (a Text row) or via the
  menu; `settings::text_value` now gives any typed value's current text.
- **Edge visualizer** (`"edge"`): built in `widgets::edge` (needs the desk's size), 80 bars over
  the whole width, bass in the middle, rising from the foot (or from the bar when it's at the
  bottom); not draggable, not resizable, not in the input region (no `blocks`).
- **New-song card** (`PanelKind::Song`, `cards::song`, `show_song`/`notice_song`): Overlay,
  anchored to the bar's edge with exclusive zone 0 (so it sits just off the bar), empty input
  region, 4.5 s by a generation-checked timer. Shown when (bus, artist, title) of a playing
  player changes, not within 5 s of start, not while the media menu or control centre is open;
  `song_popup = false` turns it off. While it shows, the capture runs too (`watch_spectrum`).
- **Colours for apps** (`appcolors.rs`, `[colors] apps`, four switches in Settings → Look): sent
  at start, on reload and on every wallpaper palette (`send_app_colors`).

Verified: 47 tests; snapshots of the desktop with note, photo frame and edge bars, the editor
(frames, ×, size badge path), the menu (for a widget), the song card; nested niri: colour files
written for foot/alacritty/gtk into a scratch XDG_CONFIG_HOME, the song card's layer maps when a
player starts playing and is gone after its time, not again for the same song; the capture
starts for it. **Not verified (needs the user)**: right-clicking the wallpaper and widgets,
the menu's items by pointer, the wheel resizing, kitty's live reload (not exercised, to leave
the user's kitty alone), GTK apps picking the file up. The user had already moved widgets by
pointer with the first editor (widgets.json held their drags), so dragging works.

How to test in nested niri without touching the real session: see "Verifying changes"; the
fake player (`examples/fixtures`) is on the shared session bus, so the user's real shell sees
it too (a second `parec` from the real shell is expected); stop it with `pkill -x fixtures`,
never `pkill -f` with a pattern that's also in your own command line (it killed the command's
own shell once).

### Settings window, widget editor, visualizer (2026-11-21, after the user asked)

- **Settings is an ordinary window** now (see Panels above), tiled by niri like any app; the
  bar's gear and the control-centre tile only open it (`Action::ToggleSettings` →
  `toggle_settings(Some(true))`), `msg settings` still toggles. Ctrl+W/Ctrl+Q close, Esc only
  lets a typed value be, the wheel and Page Up/Down scroll the page.
- **Widget editor**: right-click a widget, Settings → Desktop → Arrange, or `msg widgets
  [edit|done]`. Add/remove write `[widgets] show` through `set_setting` (comments kept). Drags
  snap to 8 px while editing. Widget pieces now `blocks` (before, `Surf::hit` skipped them, so
  a press on a widget found nothing, and the old drag-to-move couldn't start).
- **Visualizer** widget (`"visualizer"`): mirrored bars from `model.spectrum`, hidden unless a
  player plays; a placeholder in the editor.
- build.rs reads `CARGO_MANIFEST_DIR` at run time (the folder was moved from
  ~/Projects/quickshell/asterism; the cached build script still looked there).

Verified: snapshots of the window at 1200 and 760 wide, the desktop and the editor; in nested
niri, the window maps (`niri msg windows`: "Settings", asterism-settings, tiled, focused),
closes by `msg`, the desk moves Bottom ↔ Overlay with keyboard none ↔ exclusive, placeholders
show, `parec` starts with a (fake) player and stops when it leaves (<1% CPU itself). Not
verified (needs the user): clicking in the editor (add, ×, drag, Done), moving the window by its
sidebar, the bars moving with real music.

### Window overview (2026-11-21)

`overview.rs` + `app/overview.rs`, `PanelKind::Overview`, `msg overview`, right-click on the
pages, the user's Mod+O. niri has no per-window capture (only output screencopy), so it's a
map, not thumbnails: `Window::rect` comes from niri's layout (`niri::rects`: columns side by
side, as wide as their widest tile, 16 px gaps; tiles stacked; floating at
`tile_pos_in_workspace_view`) or Hyprland's `at`/`size`, and `overview::layout` scales a
workspace's rects to fit its card. Commands `FocusWindow`, `CloseWindow`, `MoveWindow(id, ws)`:
niri JSON checked against the live socket with a nonexistent id (all "Handled"); Hyprland's
plain forms are standard (`focuswindow`, `closewindow`, `movetoworkspacesilent ws,address:`),
its Lua forms are guesses, unconfirmed. Drag: a press on `ov.win.*` picks it up (`Carry`), the
ghost follows motion, release < 8 px = click, else dropped on the `ov.ws.*` card under it.
Verified by snapshot (demo and the user's real windows) and tests. Not verified: clicking and
dragging for real.

### Bluetooth pairing (2026-11-21)

`services/bluetooth.rs`: the shell registers `org.bluez.Agent1` at
`/dev/asterism/bluetooth_agent` (capability KeyboardDisplay, RequestDefaultAgent; again
whenever BlueZ's name gets a new owner). Each question → `Update::Pairing(Some(Pairing))` → the
`PanelKind::Pair` card (`cards::pair_card`) → `Action::PairAnswer` → `Command::PairAnswer` →
the oneshot the agent method awaits (60 s, then no). No = `org.bluez.Error.Rejected`.
AuthorizeService lets trusted devices through without asking. The menu scans 30 s on open
(`ScanBluetooth`, "btscan" in `requested`), lists named strangers with RSSI under Nearby;
Pair → trust → connect → a notification; right-click twice forgets (RemoveDevice). Tested:
the agent over a real (session) bus in `answers_pairing_questions`; cards by snapshot. **BlueZ
is inactive on the user's machine**, so pairing a real device is untested.

### Fingerprint unlock and the wifi password prompt (2026-11-21)

- **Fingerprint** (`lock.rs` `fingerprint()`): on `locked`, a thread with its own tokio runtime
  asks fprintd (system bus): GetDefaultDevice → ListEnrolledFingers(user) → Claim → VerifyStart
  "any", listening for VerifyStatus; match → unlock, no-match/retry → hint, restart a round when
  `done`. No reader or no fingers: silently password-only. `[lock] fingerprint` (default on).
  **The user's laptop has an Elan reader, USB 04f3:0c90, that libfprint doesn't support yet**
  (`fprintd-list` says "No devices available"), so this is verified only for the no-reader path
  (nested niri). Worth retrying when libfprint gains the device.
- **Wifi password** (`app/wifi.rs`, `PanelKind::Wifi`, `cards::password_card` shared with polkit
  via `cards::Ask`): secured + not saved (`AccessPoint::known`, from Settings.ListConnections)
  → the card; `Command::ConnectWifiWith(ssid, Secret)` → `network::join`:
  AddAndActivateConnection (key-mgmt sae for WPA3-only, else wpa-psk), watch Active.State for
  45 s, delete the saved connection on failure, `Update::WifiJoined`. 802.1X networks are
  marked and refused with a message. The password never reaches a command line; the String
  copy is zeroed after the call. Verified: snapshot of the card, saved-network detection on the
  real machine (counts only). Not verified: joining with a real password (needs the user).

### Second round (2026-11-21): dashboard, desktop widgets, settings

- **Dashboard** (`PanelKind::Dashboard`, opens from the CPU/memory rings instead of the old
  per-core menu, `msg dashboard`): history (60 samples × 2 s) of CPU, memory, GPU
  (`gpu_busy_percent`, amdgpu), network; disks (statvfs of real filesystems); processes (CPU from
  tick deltas, full names from cmdline when comm is cut at 15); End = SIGTERM, armed by a first
  click, never offered for ESSENTIAL session processes. Verified by snapshot and live open/close.
- **Desktop widgets** (`widgets.rs`, `app/desk.rs`): clock, weather, media (+ LRCLIB synced
  lyrics, `services/lyrics.rs`, fetched once per song, "none" remembered), calendar, system.
  Verified by snapshot (`--panel wallpaper` now draws them) and live (`asterism-desktop` layer).
  Not verified: dragging (needs the pointer), lyrics with a real player (format checked against
  LRCLIB's API).
- **Settings** (`settings.rs`, `PanelKind::Settings`, control-centre tile, the bar's gear when
  `commands.settings` is empty, `msg settings`): writes with toml_edit then `App::reload`; inline
  comments survive (decor copied). Tested against config.example.toml. Not verified: clicking
  through it (needs the pointer).

### The feature batch (2026-11-21)

The user picked these from a list of ETEA / cykler-caelestia features. All build, 32 tests pass;
how each was checked:

- **Lock screen** (`lock.rs`, `app/idle.rs`, `services/login.rs`). Separate process named
  `asterism-lock` (PR_SET_NAME, so `pkill -x asterism` can't kill it); pid file
  `$XDG_RUNTIME_DIR/asterism-lock.pid` written on `locked`; password via `unix_chkpwd USER
  nonull` (password + NUL on stdin, exit 0 = right; a wrong one gave exit 7 here); recovery
  `asterism unlock` (writes `$XDG_RUNTIME_DIR/asterism-unlock`, polled twice a second). Triggers:
  `msg lock`, logind Session.Lock, PrepareForSleep with a "delay" inhibitor (waits ≤3 s for the
  pid file), ext-idle-notify after `[lock] idle` minutes. Verified in nested niri: lock drawn,
  `msg lock`, idle (1 min), outside unlock; on the real session: the inhibitor is held
  (`systemd-inhibit --list`). **Never tested: typing the real password** (needs the user).
  Never lock the user's real session to test.
- **Clipboard history** (ext-data-control). Nested-niri verified: text, multi-line, PNG with
  thumbnail. Not verified: choosing one to paste back (needs keys/clicks).
- **Screenshots/recording**: menu from the tools' capture button; niri's own screenshot actions
  + a thumbnail notification; wf-recorder for recording (not installed here: untested).
- **Timers** (countdown, focus, stopwatch): unit tests + bar ring seen in nested niri.
- **Weather** (Open-Meteo, place from `[weather] city` or the time zone's city; nothing else
  sent): live fetch for Kathmandu seen in the menu and bar.
- **Night light** (wlr-gamma-control): on/off verified on the real screen; schedule by tests.
- **Shortcuts sheet**: parsed the user's real niri config correctly (snapshot).
- **Launcher** `:emoji` (bundled assets/emoji.tsv, colour via `Font::emoji()` → Noto Color
  Emoji first) and `>ssh`; **battery alerts**; **per-app notification rules**.

User's niri binds added: Mod+Alt+L lock, Mod+Ctrl+V clipboard, Mod+Shift+Slash shortcuts.

### Earlier: the "hairline" redesign (2026-11-20)

### The redesign (latest round)

Done and checked by snapshot (`--panel wallpaper --menu …` for every menu, the control centre,
launcher, toasts, OSD and polkit dialog, with the user's wallpaper and with none): palette from
the wallpaper, `line` style (new default), asterism workspaces, underline hover, outlined cards
with shadow, thin sliders, compact switches, outlined tiles, capital group labels, `frame` style
with drawers. Live on niri: bar plus the three `asterism-frame` edges map (frame style). Dead star
code removed (`Prim::Star` stays out; `draw_star` remains only for the opt-in `world` wallpaper).
Not yet seen by the user live: everything in the new look — ask for their impressions first.

### Done and verified on niri 26.04 (by script, snapshot, or both)

- **Bar**: pages (constellations or numbers; niri workspaces per output, Hyprland groups),
  clock, media with sliding title, resources (CPU/memory rings, temperature, network rates), pages as dots, numbers or kanji (`bar::kanji`, drawn through a system CJK font by fallback; the current one in the accent with a bōten emphasis dot, no circle — the user asked for that; the dot moved from above to below the character on 2026-11-24, at their request; placed by the size, 0.47 of it below the middle plus 4 px × the bar's scale, radius 2.2 × scale, so it stands clear of 二's lower stroke at 1× (closer, the user saw it read as part of the character twice: judge such gaps at scale 1, a 4× snapshot flatters them); it takes the hover underline's place, so the current kanji page has no underline (`lift = !active`)),
  tray, tools (screenshot, colour picker, clipboard, microphone, stay awake), status
  (notifications, keyboard layout, network, bluetooth, volume, battery, settings, session),
  optional `launcher` button. Styles line / frame / floating / islands / transparent;
  top or bottom; per-output bars; middle region shifts and shrinks the title on narrow outputs.
- **Menus**: calendar with moon phase, media (cover, seek, controls, player choice), sound
  (volume, brightness, outputs, mic, per-app volume), network (wifi toggle, nearby networks),
  bluetooth, battery + power profiles, session (second click for log out/restart/shut down),
  machine (a bar per core), traffic, keyboard layouts, notification centre, tray app menus with
  submenus. Long menus scroll with a thin scroll bar; full keyboard navigation.
- **Notifications daemon**: pop-ups with pictures, actions, urgency, hover-to-hold, replace,
  close-by-app, expiry, do not disturb, centre with clear all. Verified with `notify-send` on a
  private bus. Yields to another daemon. On the user's machine it is the daemon now (Noctalia
  stopped); a live `notify-send` showed as an Asterism pop-up.
- **Launcher**: full-screen app grid spanning 80% of the width (`SPAN`; columns from `MIN_CELL_W` 144, cells stretch to fill), search field, 64 px icons loaded at 128 px, pages with
  asterism dots, arrows move in 2D via `Launcher::columns`/`per_page` remembered at build),
  alphabetical when empty, ranked search when typing (name, initials, keywords, exec,
  descriptions by word start), maths, `>` commands, `?` web search, apps in their own systemd
  scope. Snapshot `--panel launcher` fetches real icons.
- **Wallpaper changer** (`wallpapers.rs`, `app/wallpaper.rs`, `PanelKind::Wallpapers`):
  full-screen picker of the folder's pictures (`[wallpaper] directory`, else the picture's
  folder, else ~/Pictures/Wallpapers) as 16:10 thumbnails cached in
  ~/.cache/asterism/thumbnails (made 3 at a time, only for the page shown), the current one
  ringed with a check; click/Enter sets it, Shuffle/R random, arrows/pages like the launcher.
  Setting a picture: `wallpapers::remember` writes ~/.local/state/asterism/wallpaper (chosen
  path + the config's `image` at the time; `Config::load` applies it unless the config's line
  changed since), backdrops repaint, colours regrow via `Command::WallpaperPalette` →
  `Update::WallpaperPalette` → `App::repaint_everything`. `interval` minutes rotates at random
  (checked in `tick`, paused while the picker is open). `msg wallpaper [open|close|next|
  previous|random|set PATH]`; a control-centre tile opens it. Verified live on niri (open,
  close, next, random, set; ~38 MB at start, ~55 MB after changes) and by snapshot with 232
  pictures. Not yet verified by the user: picking by pointer and keys.
- **OSD** for volume/brightness/layout changes from any source; brightness via logind.
- **Stay awake** via the idle-inhibit protocol (systemd-inhibit fallback).
- **Control socket** `asterism msg …` and single-instance guard.
- **Polkit agent** (`services/polkit.rs`, dialog `cards::auth`, `PanelKind::Auth`): registers as
  the session's authentication agent, picks the user (you when allowed, else the first allowed
  account), talks the helper's line protocol (`PAM_PROMPT_ECHO_OFF`, `SUCCESS`/`FAILURE`), lets
  you retry, honours `CancelAuthentication`. Passwords live in `model::Secret` (zeroed on drop,
  redacted in Debug, never logged). Verified live on niri with polkit 128: registration, a real
  request showing the dialog, and polkit cancelling it. Not yet verified: a real password
  (needs the user).
- **Control centre** (`PanelKind::Control`, builder `popups::control`): time and battery, quick
  tiles, volume/brightness sliders (dragging now lives on `App::drag`, for menus and panels),
  now playing, notifications grouped by app (older ones give way when it would run off the
  screen), session row with second-click arming. Opens from the bar's hot corner
  (`hot_corner`), `msg control`; Esc or a click beside the card closes it. Verified by snapshot
  and live open/close on niri.
- **Wallpaper** on every output (background layer): an image (cover/contain/stretch) whose
  colour seeds the scheme, else a quiet gradient in the scheme's colours, or opt-in
  (`world = true`) a planet's sky and four curved hill layers. Painted on a worker thread
  (~110 ms for 1920×1200), repainted only when size, scale, planet or settings change. Verified
  live on niri and by snapshot for all four planets.
- **Performance** (re-measured 2026-11-21 after the optimization round below): ~31 MB RSS with
  the wallpaper and three widgets (was ~46–79 MB), ~0.3 % of a core idle, the pet ~1.5 %.

### Not yet verified by a person (needs real input)

- The privacy pill with a real camera app and a real screen share (casts couldn't be made
  here), Stop sharing, right-click mute.
- The wallpaper picker by pointer and keys (search, chips, foot options, More settings), the
  folder list and the portal's folder dialog; clicking a faint workspace on niri.

- Live wallpapers on the visible screen: the frame rate, ffmpeg's real CPU and memory, how a
  video looks at 50 %, the lock and idle holds; two screens each playing.
- See-through widgets (opacity, outline) and every blur switch (widgets, dock, launcher,
  overview, picker, control centre, notifications) on their real screen: seen only in nested
  niri.

- Clicking through menus, outside-click dismissal (pointer grab), sliders by drag.
- Keyboard navigation in menus opened by click (depends on the compositor giving the popup
  focus) and by `msg menu`.
- Typing in the launcher with non-US layouts.
- Stay awake actually holding off idle.
- Hyprland in general (only tested against fake sockets); Hyprland's Lua bind syntax is not
  confirmed, so README shows hyprlang binds.
- Bluetooth live, pairing above all (bluetooth.service is off on the user's machine).
- The widget editor by pointer (add chips, ×, dragging, Done) and Esc; the settings window's
  move-by-sidebar; the visualizer with real sound.
- The pet by pointer: stroking, picking up and dropping (the relative-pointer drag), the
  right-click menu, the ball by click; its sounds heard; the desktop right-click menu.
- Things by pointer and keys in the newer panels: the overview (click, drag, middle-click),
  settings (every control), the dashboard's End, dragging desktop widgets, the clipboard
  picker's Enter, the Wi-Fi card with a real password, the lock screen with the real password.
- Fingerprint unlock (the laptop's Elan reader isn't supported by libfprint yet).
- Recording (wf-recorder isn't installed).
- The polkit dialog with a real password (success, a wrong password then a retry, Cancel).
- Control centre by pointer: the hot corner, tiles, dragging its sliders, click beside the card
  to close, the session row's second click. Live checks so far were `msg control` open/close.
- The day panel by pointer and keys: the clock and top-left corner, adding/ticking/removing
  tasks, writing notes, Mod+Shift+D; the files landing in ~/Documents/Asterism.
- The dock by pointer: the edge reveal, magnify, clicks, menus, drag to reorder/pin/unpin, trash.
- Resizing widgets by their handles (sides and corners) while arranging.
- The new pets' voices (roar, chuff, growl, bleat) heard; adding and removing pets by pointer.
- Day-to-day use as the only shell (since 2026-11-21): the user hasn't reported back yet.

### Known limits

- Blur needs the compositor's ext-background-effect (niri 26+); without it the switches do
  nothing (Hyprland: layer rules, written in the README, untested). The framed control centre
  (a drawer) isn't frosted. A toast's blur region is its resting place, not its short rise-in.
  Blur on the dock follows the card only while it's mostly out (opacity > 0.5).

- No 802.1X (enterprise) wifi.
- Notification bodies are plain text (markup stripped); no inline reply.
- Toasts show on the focused output only and stay there.
- The overview has no live thumbnails (niri offers no per-window capture).
- Clipboard history is in memory only: empty after a restart (on purpose).
- The changer lists one folder at a time (no subfolders; switch from the button under its
  title): PNG, JPEG, GIF, videos (no WebP); one picture for all outputs (no per-output
  wallpapers yet). Search matches names only.
- The privacy pill sees cameras opened by the user's own processes only; an app holding a
  camera open counts, streaming or not; Hyprland's screencast event names neither the screen
  nor the window, and there's no way to stop it from outside.
- On niri the workspaces past those in use are places: each leads to niri's one empty
  workspace, which niri numbers next in line (so 七 can land on 三).
- The bare bar's ink is chosen per item from the wallpaper's still (a moving wallpaper's first
  frame), not frame by frame.
- Live wallpapers go through shm, drawn by the processor (no EGL): a video costs ~¼ core and
  ~150 MB in ffmpeg at half size. Its sound is dropped. One player per output (each its own
  ffmpeg) on several screens.
- The pets see the pointer only over the shell's own surfaces (wallpaper, widgets, bar, the
  pets): Wayland doesn't tell an app where the pointer is over other windows. They live on one
  output (the working one when they first appear).
- Dragging the pets and the widgets needs relative-pointer (niri and Hyprland have it); without
  it they fall back to surface positions, which can drift while the surface moves.
- The workspace card is a map of the windows, not pictures of them (the same as the overview).
- The day panel's notes are typed at the end only (no cursor to move, no selection); for real
  editing open notes.md. Tasks can't be reordered or edited in place (remove and add, or edit
  todo.md).
- The dock is on one output, revealed from anywhere along its edge; on
  the bar's edge it sits inside the bar and comes out from the bar's inner edge; its
  trash count is the home trash only; "recent files" was not done.
- Copying text off the screen needs slurp, grim and tesseract (not installed on the user's
  machine); it reads with tesseract's default language.

## Next progress (immediate)

0. The user to try the UI round: in the control centre (Mod+A) and the dashboard, arrows, Tab
   and Enter (a ring shows where the keys are; ← → on a slider); Mod+N then a click beside the
   menu closes it; buttons dipping when pressed and panels fading out; the launcher's MOST USED
   row; the dashboard's headings and End on hover; the picker filling the screen; the dividers
   in the bar's right side.

0. The user to see the battery notes for real: run down below 15 % (or raise "Low at" in
   Settings → Notifications → Battery above the current charge and unplug), plug in (the
   warning goes), charge to full ("Battery full"), unplug (it goes).

0. The user to try the bar's autohide (Settings → Bar → Hide it) and the dock again: touch the
   edges anywhere, use the dock's menus and clicks, and say whether the dock still hides while
   in use or stays up; a niri bind for `asterism msg bar toggle` if they want one (not added).

0. The user to try the power round: Settings → Power (set short times to see the dim, the
   screens off, and moving the pointer bringing them back), unplug to switch sets, a lid choice
   of their own, and (if they want the button) the niri bind
   `XF86PowerOff allow-when-locked=true { spawn "asterism" "msg" "power" "button"; }` (not
   added to their config).

0. The user to try the 2026-11-24 rounds by hand: the picker (type to search, the All /
   Pictures / Moving chips, the options along the foot, More settings), the folder button and
   "Choose a folder…" (the portal dialog, never opened by us), Settings → Wallpaper → Wallpaper
   folder, clicking a faint workspace on niri, the bar over light and dark wallpapers, the
   kanji dot at 1×.

0. The user to try the privacy pill: join a call or open a camera app (Mod+Space → a browser
   test page), share the screen (a browser's screen share or OBS through the portal), and see
   the pill, its tooltip and its menu; Stop sharing from the menu; right-click to mute. Report
   which app names come out wrong.

0. The user to try Settings → Bar → Arrangement: pick an item, Earlier/Later, click another
   part, take one off and put it back, "Usual arrangement"; watch the bar follow. And dragging
   on the bar: a middle-button drag, arrange mode (Settings button or `msg bar arrange`) with
   left drags, dropping off the bar, Done. A keybind for arrange mode was not added.

0. The user to try the 2026-11-23 rounds by hand: resize widgets by their sides and corners
   (Arrange widgets); the Pets page (click a pet, change its coat by picture, + to add, ×);
   whether the pets' motion now feels alive (easing, turning, glances) and the new voices
   (sounds are off in their config); the regrouped Settings (rows appearing as switches
   change, search results); the day button beside the clock (and the clock opening the
   calendar).

0. The user to try frosted glass and see-through widgets: Settings → Look (the six blur
   switches), Settings → Desktop (Widget background, outline, blur); open the launcher, overview,
   picker, control centre and notification centre with them on, and say which they keep.

0. The user to try live wallpapers: pick `street2.gif` (or a video) in the changer (Mod+W), see
   it play beside windows, plug/unplug (on battery it holds still by default), and say how a
   video looks at 50 % and what `top` shows for ffmpeg; Settings → Wallpaper has the knobs.
0. The user to try the dock: touch the edge by it, pin apps (right-click → Keep in the dock,
   or Settings → Dock), drag to reorder, the trash, the other edges and looks; Mod+D brings it
   out (added to their niri config, previous copy at config.kdl.before-dock-bind).
0. The user to try the day panel: its button beside the clock (or the top-left corner), add a
   task, tick it, write a note, and look at ~/Documents/Asterism/todo.md; Mod+Shift+D opens it
   (added to their niri config, previous copy at config.kdl.before-day-bind).
0. The user to try the previous round: hover a workspace dot, the pets' bed/yarn (menu),
   settings search, the VPN switch (their "client"); install slurp/grim/tesseract to try
   copying text off the screen.
1. **User test pass**, above all the lock screen with the real password (Mod+Alt+L), then the
   clipboard picker, timers, night light schedule; fix what breaks.
2. Try Bluetooth pairing for real once the user starts bluetooth.service.
3. The user to try the pets by hand: pick one up (the fixed drag), stroke it, feed it, play with
   the ball, and say how the synthesized sounds sound. Caching pet frames was tried and left
   (a moving pet never repeats a picture; see the second optimization round).
4. The user to watch a wallpaper change animate (Settings → Wallpaper: Change by itself, or
   Mod+Shift+W) and say how it feels; then the desktop's round two (right-click menus, resizing, photo frame, note,
   edge bars, song card) and the app colours (include the file in kitty.conf, gtk.css).
5. Next from the ETEA/caelestia list (offered 2026-11-21, not chosen yet): a phone link (KDE
   Connect). Done since: workspace previews on hover, the day panel, OCR, Bluetooth battery,
   the VPN tile, settings search. Day panel follow-ups, if asked: due dates or several lists,
   calendar events (an .ics file). Declined as off-theme
   or out of reach: AI chat, Google Lens, stocks/GitHub widgets, a music library, SDDM theme,
   ETEA's planet/orbit and lock scenes.

(The control centre's keyboard navigation, night light tile and left hot corner, now the day
panel's, exist.)

Wallpaper follow-ups (small, any time): per-output pictures, WebP.

## Future plan (later rounds, roughly in order)

4. **i18n** (French and English, like ETEA); a stable AUR package (`asterism`, from tagged
    releases) beside `asterism-git`, once the user tags one.

When starting any of these: write the plan in a short message to the user first, keep the
pure-Rust constraint, add snapshot support for anything visual (`--panel`/`--menu`), add tests
for parsing/protocol logic, and update this file's progress sections when done.
