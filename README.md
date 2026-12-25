<p align="center"><img src="assets/logo/asterism.svg" alt="The Asterism mark: five stars in a W, joined by a thin line, the brightest one ringed in the accent" width="112"></p>

<h1 align="center">Asterism</h1>

<p align="center">
  <b>A quiet, complete desktop shell for niri and Hyprland, written in pure Rust.</b><br>
  Bar · launcher · dock · control centre · notifications · lock screen · widgets · wallpapers · settings, in one small program.
</p>

<p align="center">
  <a href="LICENSE"><img src="https://img.shields.io/badge/licence-GPL--3.0--or--later-blue" alt="Licence: GPL-3.0-or-later"></a>
  <img src="https://img.shields.io/badge/Wayland-niri%20%C2%B7%20Hyprland-6e56cf" alt="Wayland: niri and Hyprland">
  <img src="https://img.shields.io/badge/Rust-2024%20edition-b7410e" alt="Rust, 2024 edition">
</p>

<p align="center">
  <img src="screenshots/readme/hero.png" alt="The Asterism desktop: the bar along the top, widgets on the wallpaper, the control centre open on the right">
</p>

Asterism draws everything a Wayland desktop needs around your windows, in one consistent look
whose colours come from your wallpaper. It speaks Wayland directly, draws on the CPU with
tiny-skia, and uses no GTK, Qt or QML.

| | |
|---|---|
| **Compositors** | niri, and Hyprland (the Lua config of 0.55+ and older hyprlang) |
| **Footprint** | ~27 MB of memory, ~0.3 % of one core at rest |
| **Dependencies** | one system library (libxkbcommon); everything else optional, found at run time |
| **Configuration** | a Settings app, or one commented TOML file, applied live |
| **Licence** | GPL-3.0-or-later |

> **Status:** version 0.1. Used every day as a complete shell on niri. Hyprland is supported but
> tested less; reports are welcome.

## Contents

- [Getting started](#getting-started)
- **Features:** [Highlights](#highlights) · [Look and feel](#look-and-feel) · [The bar](#the-bar) · [Control centre](#control-centre) · [Your day](#your-day) · [Launcher](#launcher) · [Dock](#dock) · [Window overview](#window-overview) · [The desktop](#the-desktop) · [Pets](#pets) · [Notifications](#notifications) · [Settings](#settings) · [Dashboard](#dashboard) · [Clipboard and shortcuts](#clipboard-and-shortcuts) · [Timers and weather](#timers-and-weather) · [Security and devices](#security-and-devices) · [Power](#power) · [Screenshots and recording](#screenshots-and-recording)
- **Reference:** [Keybindings](#keybindings) · [Configuration](#configuration) · [Commands](#commands) · [Requirements](#requirements) · [Your data](#your-data) · [Performance](#performance)
- **Help:** [Troubleshooting](#troubleshooting) · [Known limits](#known-limits) · [Contributing](#contributing) · [Credits and licence](#credits-and-licence)

## Getting started

### 1. Install

One line, as your own user (no root needed):

```sh
curl -fsSL https://raw.githubusercontent.com/sanjay-np/asterism/main/install.sh | sh
```

It installs the program to `~/.local/bin/asterism`, Settings in your app launcher with its
icon, a systemd user unit (not enabled), and a starting `~/.config/asterism/config.toml` if you
have none. It uses the prebuilt program from the latest release (one is built from every change
to `main`), and builds from source when there's none for your machine (that needs [Rust](https://rustup.rs) 1.88 or newer, git, a C
compiler and libxkbcommon's development files; the script says what's missing). It never
touches your compositor's config, and ends by printing the lines to add there.

Options go after `sh -s --`, for example `… | sh -s -- --source`:

| Option | Does |
|---|---|
| `--source` | Build from source even when a release exists |
| `--version v0.1.0` | Install that release instead of the latest |
| `--prefix DIR` | Install under `DIR` instead of `~/.local` |
| `--uninstall` | Remove what it installed (add `--purge` to remove your settings too) |

<details>
<summary>Other ways: the AUR, or building by hand</summary>

**Arch Linux** (AUR): `paru -S asterism` for tagged releases, or `paru -S asterism-git` for the
latest commit (or `yay`). Both install `/usr/bin/asterism` and the same files system-wide.

**By hand** (Rust 1.88 or newer, and libxkbcommon):

```sh
git clone https://github.com/sanjay-np/asterism.git && cd asterism
cargo build --release
install -Dm755 target/release/asterism ~/.local/bin/asterism
install -Dm644 contrib/asterism-settings.desktop ~/.local/share/applications/asterism-settings.desktop
install -Dm644 assets/logo/asterism.svg ~/.local/share/icons/hicolor/scalable/apps/asterism.svg
```

</details>

### 2. Start it with your session

Stop your previous bar or shell from starting, then add Asterism.

**niri** (give the full path; niri may not have `~/.local/bin` on its `PATH`):

```kdl
spawn-at-startup "/home/you/.local/bin/asterism"   // from the AUR: "/usr/bin/asterism"
```

**Hyprland:** `exec-once = asterism` (hyprlang), or `hl.exec_cmd("asterism")` in a
`hyprland.start` handler (Lua config).

**systemd** (any compositor that starts `graphical-session.target`):

```sh
systemctl --user enable --now asterism.service
```

### 3. Add a few keys

Bind the panels you'll use most; the full set is under [Keybindings](#keybindings). In niri's
`binds { }`:

```kdl
Mod+Space { spawn "asterism" "msg" "launcher"; }
Mod+A     { spawn "asterism" "msg" "control"; }
Mod+Alt+L { spawn "asterism" "msg" "lock"; }
```

### 4. Make it yours

Open **Settings** (the gear in the bar, or `asterism msg settings`). Every change is saved to
`~/.config/asterism/config.toml` and applied at once. Choose a wallpaper with **Mod+W** or the
control centre's Wallpaper tile, and the colours follow it.

**Coming from another shell?** If your lid switch was set to make the old shell lock, change it
to a plain `systemctl suspend`: Asterism locks before every sleep by itself.

**Updating:** run the install line again (it keeps your settings), then restart the shell with
`pkill -x asterism; setsid -f ~/.local/bin/asterism`. Apps you started, and an open lock
screen, keep running. From the AUR: `paru -Syu`.

**Uninstalling:** `curl -fsSL https://raw.githubusercontent.com/sanjay-np/asterism/main/install.sh | sh -s -- --uninstall`
(add `--purge` to remove your settings too), then take Asterism out of your compositor's startup
and keybindings.

## Highlights

| | |
|---|---|
| **Colour from your wallpaper** | A Material 3 scheme grown from each new wallpaper, for the bar, menus, widgets and, if you like, your terminal and GTK apps; optional frosted glass |
| **A bar you arrange** | Five styles, workspaces as dots, numbers or kanji, and every item movable by dragging it along the bar |
| **Everything in reach** | An app launcher with maths, emoji and SSH; a dock; a window overview; clipboard history; a keyboard-shortcut sheet |
| **Your day** | Timers, a to-do list and notes, kept as plain Markdown files |
| **A living desktop** | A searchable wallpaper picker, animated transitions, video and GIF wallpapers, widgets you place and size by hand, a music visualizer |
| **The serious parts** | A lock screen with fingerprint, a polkit agent, Wi-Fi password prompts, Bluetooth pairing, a notification daemon, power management |
| **Know what's watching** | A privacy pill while an app uses your microphone, a camera or your screen |
| **A little life** | Optional pets (cats, foxes, birds, pandas, tigers, lions) that live on the screen and react to you |
| **Scriptable** | Every panel and action through `asterism msg …` |

## Look and feel

Asterism's look is called *hairline*: flat surfaces edged with a one-pixel outline, cards with
a soft shadow, and the accent colour used sparingly, to mark what's on.

**Colour comes from the wallpaper.** The scheme grows from the colour that stands out most in
your picture and changes with it; `[colors] accent` sets one yourself. It's dark by default;
Settings → Look → Scheme makes it light, or light by day and dark by night (from sunrise to
sunset at the weather's place, or hours of your own), and tells apps that follow the desktop's
preference. Bar icons and widgets can be *tinted* (the default), *accent*, *colourful* or
*plain*. Corners can be rounded, small or square.

<p align="center"><img src="screenshots/readme/colours.png" alt="The same desktop in four colour schemes, each grown from a different wallpaper"></p>

**Five bar styles:** `line` (the default), `floating`, `islands`, `transparent`, and `frame`,
which runs a thin frame round the screen and hangs menus from the bar like drawers. The
`transparent` bar reads the wallpaper under each item, and turns its words and icons dark where
the picture is light (light where it's dark, in the light scheme). The desktop's clock and
see-through widgets do the same.

<p align="center"><img src="screenshots/readme/bars.png" alt="The bar in the line, floating, islands, transparent and frame styles"></p>

<p align="center"><img src="screenshots/readme/frame.png" alt="The frame style with the calendar open as a drawer" width="80%"></p>

**Workspaces** as an *asterism* (a dot each, busy ones joined by a line, the current one ringed),
as numbers, or as kanji with the current one marked by a *bōten* (傍点), the emphasis dot of
Japanese type.

<p align="center"><img src="screenshots/readme/workspaces.png" alt="Workspaces as joined dots, as numbers and as kanji"></p>

**Frosted glass** is opt-in: the compositor blurs what's behind the dock, the launcher, the
overview, the wallpaper picker, the control centre, notifications and widgets (Settings → Look →
Frosted glass). It needs the ext-background-effect protocol (niri 26 has it); on Hyprland, use
layer rules such as `layerrule = blur, asterism-dock`.

## The bar

| Module | Shows | Click | Right click | Scroll |
|---|---|---|---|---|
| `launcher` | An apps button | Launcher | | |
| `pages` | Workspaces (at least `pages` of them, 8 by default); hover one for a card of its windows | Go there | Window overview | Next / previous |
| `clock` | Time and date | Calendar | | |
| `day` | A checklist with how many tasks are left | [Your day](#your-day) | | |
| `weather` | Current weather | Forecast | | |
| `media` | What's playing (MPRIS) | Player menu | Play / pause | |
| `resources` | CPU, memory and temperature rings, network speed | Dashboard, traffic | | |
| `tray` | Background apps (StatusNotifierItem) | Activate | App menu | Scroll the app |
| `tools` | Screenshot and recording, colour picker, clipboard, microphone, stay awake | Menu, run or toggle | | |
| `status` | Timers, notifications, keyboard layout, network, Bluetooth, volume, battery, control centre, settings, session | Their menus | Mute, Bluetooth, do not disturb | Volume |
| `custom/NAME` | What a command of your own prints | Commands of your own | | |

<p align="center"><img src="screenshots/readme/menus-1.png" alt="The music, sound, network and weather menus"></p>
<p align="center"><img src="screenshots/readme/menus-2.png" alt="The calendar, timers, notification centre and battery menus"></p>

**Menus:** a calendar with the moon's phase; music (cover, seek bar, other players); sound
(volume, brightness, output device, microphone, per-app volume); network (Wi-Fi, saved VPNs);
Bluetooth (devices, battery levels, pairing); battery and power profiles; timers; weather;
screenshots; session (log out, restart and shut down ask twice); traffic; keyboard layouts;
notifications; privacy; and every tray app's own menu. All of them work from the keyboard:
arrows, Tab, Home/End and Page Up/Down move, Enter activates, ← → nudge sliders and change
months, Esc closes.

**The privacy pill.** While an app uses the microphone, a camera or the screen, a small pill
appears before the status icons, with one icon for each. Hover it to see which apps; click it
to mute the microphone or (on niri) stop a screen share. Settings → Bar → Privacy chooses what
it watches.

<p align="center"><img src="screenshots/readme/privacy.png" alt="The privacy pill lit in the bar with microphone, camera and screen icons, and its menu: the apps using each, a switch to mute the microphone, and buttons to stop the screen shares" width="55%"></p>

**Your phone.** With KDE Connect running and a phone paired, a phone icon with its charge joins
the status icons while it's in reach; its menu rings it (to find it), pings it, or sends it
what's on the clipboard. `[phone] enabled = false` hides it.

**Arranging it.** Drag any item with the middle button to move it along the bar, or drop it
well off the bar to take it away. For plain left-button drags, turn on arrange mode (Settings →
Bar → Arrange, or `asterism msg bar arrange`) and press **Done** when finished. Settings → Bar →
Arrangement does the same with buttons, and brings back what you took off.

**Hiding it.** Settings → Bar → Hide it (`autohide = true`) puts the bar out of sight and gives
its room to windows. Touch that edge of the screen to bring it out; it slides away when you
leave it and stays while one of its menus is open. Not available with the `frame` style.

**Items of your own.** A `[modules.NAME]` table and `custom/NAME` in `[layout]` put a
command's output on the bar: run every few seconds or minutes, or kept running with each line it
prints shown as it comes. Clicks and the wheel run commands of their own. It reads plain lines
(the words, then a tooltip) or Waybar's JSON (text, tooltip, class, percentage, which draws a
ring), so most Waybar scripts work as they are:

```toml
[layout]
right = ["custom/updates", "tools", "tray", "status"]

[modules.updates]
command = "checkupdates 2>/dev/null | wc -l | sed 's/^0$//'"   # an empty line hides it
every = 1800
icon = "down"
label = "Updates waiting"
left = "kitty -e sudo pacman -Syu"
```

`asterism msg module updates` runs one again at once, from a script or a keybinding.

**Hot corners:** the top-right corner opens the control centre, the top-left corner your day.

## Control centre

The top-right corner, Mod+A, or `asterism msg control` (pictured at the top of this page): quick
tiles (Wi-Fi, VPN, Bluetooth, do not disturb, stay awake, microphone, power profile, night
light, wallpaper, settings), volume and brightness, what's playing, notifications grouped by
app, and lock, sleep, log out, restart and shut down. Arrows and Tab move from one control to
the next; Enter or Space uses it.

## Your day

Its button beside the clock, the top-left corner, Mod+Shift+D, or `asterism msg day`.

<p align="center"><img src="screenshots/readme/day.png" alt="The day panel: date, timers, a to-do list and notes"></p>

- **Timers:** a focus session, or a 5, 10 or 25-minute countdown.
- **To do:** type a task and press Enter; click to tick it, × to remove it.
- **Notes:** click and write; Tab switches between the task field and the notes. The arrows,
  Home/End (Ctrl for the whole text) and Delete move and edit at the cursor.

Both are plain files you can edit anywhere: `~/Documents/Asterism/todo.md` (a Markdown
checklist) and `notes.md`, saved as you type; what another program adds meanwhile stays. Move them with `[day] folder`.

## Launcher

The apps button, Mod+Space, or `asterism msg launcher`: your apps in a paged grid, the ones you
open most in a row at the top. Typing also finds the windows you have open, by title or app, in
a row of their own above the apps: Enter goes to that window.

<p align="center"><img src="screenshots/readme/launcher.png" alt="The launcher: a search field over a grid of apps"></p>

Search matches names, initials (`vsc` → Visual Studio Code), keywords and descriptions, putting
the apps you use most first. It also understands:

| Type | Result |
|---|---|
| `2*pi`, `= sqrt(2)` | The answer; Enter copies it |
| `> command` | Runs the command |
| `>ssh name` | Hosts from `~/.ssh/config`; Enter connects in your terminal |
| `:heart` | Emoji by name; Enter copies one |
| `@`, `@ notes` | Every open window, or those that match; Enter goes there |
| `? question` | A web search |

Apps start in their own systemd scope, so restarting the shell never takes them down.

## Dock

Your apps on a card at one edge of the screen (the bottom by default).

<p align="center"><img src="screenshots/readme/dock.png" alt="The dock: the apps button, Firefox named as the pointer rests on it, Files, a terminal with three windows, the focused editor marked by an accent pill, an app without an icon on a quiet tile, and the trash" width="70%"></p>

- **Bring it out** by resting the pointer on its edge of the screen for a moment (anywhere
  along it; brushing past doesn't count), by pushing against that edge, with Mod+D, or
  `asterism msg dock`. It slides away once the pointer isn't on it.
- **Pinned apps** keep their places; **open apps** follow, with a dot for each window.
- **Click** to go to an app (again for its next window) or start it; **middle-click** starts
  another; **right-click** lists its windows and offers pin, unpin and close.
- **Drag** to reorder, to pin an open app, or off the dock to unpin.
- The **apps button** opens the launcher; the **trash** opens or empties from its menu.

Settings → Dock sets its edge, whether it hides, icon size, magnifying, corners, background and
the pinned apps. Turn hiding off and windows keep clear of it.

## Window overview

Mod+O, `asterism msg overview`, or a right-click on the workspaces: every workspace as a card
with a map of its windows.

<p align="center"><img src="screenshots/readme/overview.png" alt="The window overview: workspaces as cards with their windows laid out"></p>

Click a window to focus it, drag it onto another card to move it, middle-click to close it, or
type to find one. Resting the pointer on a workspace in the bar shows its card alone.

## The desktop

### Wallpapers

Your picture on every screen (cover, whole or stretched; PNG, JPEG, WebP), or a quiet gradient in the scheme's
colours. The picker opens with Mod+W, the control centre's Wallpaper tile, or
`asterism msg wallpaper`.

<p align="center"><img src="screenshots/readme/wallpapers.png" alt="The wallpaper changer: the folder button, a search field and kind chips over a grid of thumbnails (the current one ringed, a GIF marked), and the fill, change and play options along the foot"></p>

- **Pick** one with a click, or the arrows and Enter; **type** to find one by name.
- **Change folder** with the button under the title: your desktop's folder dialog, recent
  folders, or the ones around this one.
- **Shuffle** (Ctrl+R, or Mod+Shift+W from anywhere) picks one at random.
- **One screen or all:** with two screens or more, chips beside the search choose which one
  the picture goes to (or `asterism msg wallpaper screen NAME PATH`). When every screen has its
  own, shuffling and changing by itself move each of them on.
- **Along the foot:** how it fills the screen, how often it changes by itself, and whether
  moving ones play.

**Every change animates**, a different way each time (fade, wipe, circle, blinds, ink, pixels or
slide), or always the one you choose.

<p align="center"><img src="screenshots/readme/transitions.png" alt="Three wallpaper transitions caught halfway: ink, circle and blinds"></p>

**Live wallpapers:** a video (mp4, webm, mkv and more, through `ffmpeg`) or an animated GIF
works like any picture. It holds still behind a window covering most of the screen (80 %,
Settings → Wallpaper → Moving wallpapers), on battery (unless you allow it),
while locked, and when you're away. Settings → Wallpaper → Sharpness trades detail for CPU.

### Widgets

Small cards on the wallpaper, under your windows: a clock, the weather, a month calendar, what's
playing (with synced lyrics), a music visualizer, the machine's load, a photo frame and a sticky
note.

<p align="center"><img src="screenshots/readme/desktop.png" alt="Widgets on the desktop: clock, weather, music, visualizer, note, calendar and system load"></p>

**To arrange them**, right-click the desktop and choose *Arrange widgets* (or Settings →
Desktop). Drag a widget to move it, drag its sides or corners to resize it, × to remove it, the
strip at the top to add more, and Done to finish. Their background can be anything from solid
to see-through, with an outline and frosted glass if you like.

<p align="center"><img src="screenshots/readme/arrange.png" alt="Arranging widgets: frames with close buttons and a strip to add more"></p>

### Also on the desktop

- **The desktop menu:** right-click the wallpaper for *Arrange widgets*, *Change wallpaper*,
  *Another wallpaper* and *Settings*; right-click a widget for its own items too.
- **Colours for your apps:** with `[colors] apps` (or Settings → Look), the scheme is written
  for **kitty**, **foot**, **Alacritty** and **GTK** as files of their own. Include the file once
  (Settings shows the line) and the app follows every wallpaper change; your own configs are
  never edited.
- **Night light:** warmer colours through the compositor's gamma control, from the control
  centre or on a schedule (sunset to sunrise, or set times).
- **Weather on the screen:** snow, rain, autumn leaves or cherry petals falling over the
  desktop (or only on the wallpaper), or whatever is falling outside. It piles up along the
  foot of the screen, on the dock and on windows' tops, slides off a window you move, and
  thaws away slowly. Over the wallpaper, the pointer pushes falling snow aside and sweeps
  drifts, and snow settles on it while it rests; **click** to puff it about, **drag and let go**
  to throw a snowball (or a handful of leaves). The intensity goes from a few flakes to a
  blizzard (`asterism msg sky more` / `less`). From December 1 to January 8 a decorated fir
  stands in the snow with fireworks far off; at Halloween, lanterns and ghosts. Settings →
  Weather → Weather on the screen, or `asterism msg sky snow`.

## Pets

Optional companions that live on the screen above your windows, as many as you like: a **cat**,
**fox**, **bird**, **panda**, **tiger** or **lion**, each in real coats or the wallpaper's
colours.

<p align="center">
  <img src="screenshots/readme/pet-fox.png" alt="The red fox in every pose" width="49%">
  <img src="screenshots/readme/pet-cat.png" alt="The tabby cat in every pose" width="49%">
  <img src="screenshots/readme/pet-bird.png" alt="The sparrow in every pose" width="49%">
  <img src="screenshots/readme/pet-panda.png" alt="The giant panda in every pose" width="49%">
  <img src="screenshots/readme/pet-tiger.png" alt="The Bengal tiger in every pose" width="49%">
  <img src="screenshots/readme/pet-lion.png" alt="The lion in every pose" width="49%">
</p>

They nap when tired, ask to be fed, chase the pointer and pounce, sway to music, sleep while
you're away, and keep each other company. **Click** one to stroke it, **drag** it to pick it up,
and **right-click** it to feed it, play with a ball or yarn, give it a bed, or put it away. They
speak now and then with synthesized voices (never in do not disturb or while locked).
With weather on the screen they walk on the drift and leave tracks, get snowed on and shake
it off, leap at falling leaves and flakes, and (cats, lions and birds) hunker down in the rain;
a snowball makes them jump.

Choose them in Settings → Pets, or with `[pet] pets = ["cat:ginger", "panda"]`.

## Notifications

Asterism is your **notification daemon** unless another one is running. Pop-ups show pictures
and action buttons; the notification centre (the bell, or Mod+N) has *do not disturb* and *clear
all*; per-app rules can keep an app quiet or drop its notifications. The battery tells you when
it runs low, again when it's nearly empty, and when it's full on the charger.

<p align="center"><img src="screenshots/readme/cards.png" alt="Notification pop-ups, the new-song card, a workspace preview and the desktop menu"></p>

Also: a card when the song changes, a preview of a workspace under the pointer, and a small
level for volume, brightness and keyboard-layout changes, whatever made them.

<p align="center"><img src="screenshots/readme/osd.png" alt="The volume level"></p>

## Settings

The gear in the bar, the control centre's Settings tile, or `asterism msg settings`. An
ordinary window with pages for Look (which also picks the language: English or French, for the
bar, its menus, the launcher, notifications and the lock screen; Settings itself is English), Bar, Wallpaper, Desktop, Dock, Pets, Night light, Power,
Notifications, Weather and Timers; type anywhere to search them all. Changes are written to
`config.toml` at once, keeping your comments. Its app id is `asterism-settings`, for window
rules.

<p align="center"><img src="screenshots/readme/settings.png" alt="The Settings window on its Look page"></p>

## Dashboard

Click the CPU or memory ring, or `asterism msg dashboard`: graphs of processor, memory, graphics
and network, how full each disk is, and what's running. Click the *CPU* or *Memory* heading to
sort by it. *End* appears on the row under the pointer, asks twice, and is offered for your own
processes only.

<p align="center"><img src="screenshots/readme/dashboard.png" alt="The dashboard: graphs, disks and running processes"></p>

## Clipboard and shortcuts

**Clipboard history** (the tools' clipboard button, Mod+Ctrl+V, or `asterism msg clipboard`):
text and pictures, newest first. Type to search, Enter puts one back, Delete forgets it. It's
kept in memory only, and anything a password manager marks as secret is never read.

<p align="center"><img src="screenshots/readme/clipboard.png" alt="The clipboard history picker" width="60%"></p>

**Keyboard shortcuts** (Mod+Shift+/ or `asterism msg shortcuts`): your compositor's own bindings
as a sheet of keycaps; type to narrow it down.

<p align="center"><img src="screenshots/readme/shortcuts.png" alt="The keyboard shortcuts sheet"></p>

## Timers and weather

**Timers:** a countdown, focus rounds (25 minutes on, 5 off, set in `[timers]`), and a stopwatch
with laps. A running timer shows as a ring in the bar and notifies you when it's done.

**Weather** comes from Open-Meteo for `[weather] city` (or your time zone's city): the
temperature in the bar, the details and five days ahead in its menu.

## Security and devices

<p align="center"><img src="screenshots/readme/dialogs.png" alt="The polkit password card, the Wi-Fi password card and a Bluetooth pairing confirmation"></p>

- **Lock screen:** on Mod+Alt+L, when the system asks, before sleep, and after a while away. It
  runs as its own process, checks your password with the system's `unix_chkpwd`, and accepts a
  fingerprint through fprintd.
- **Polkit:** when an app needs administrator rights, the password is asked on a card and
  checked by polkit's own helper.
- **Wi-Fi:** a secured network asks for its password on a card; saved VPNs get a switch.
- **Bluetooth:** the menu scans for nearby devices; pairing questions come up on a card, and
  paired devices show their battery.

## Power

Settings → Power sets what happens while you're away, with separate times plugged in and on
battery: the screens dim (a laptop's backlight goes down, other screens get a dark veil), then
lock, turn off, and the machine sleeps. Any input brings the screens back. A playing video or
*Stay awake* holds all of it off, and sleep waits while music plays.

The lid (on battery, plugged in, or with another screen attached) and the power button can be
left to the system or given an action of their own: sleep, lock, the session menu, shut down or
nothing. For the button, bind its key to `asterism msg power button` (niri:
`XF86PowerOff allow-when-locked=true { spawn "asterism" "msg" "power" "button"; }`).

## Screenshots and recording

The tools' screenshot button takes a **screenshot** of a region, the screen or a window; starts a
**recording**, with or without sound (needs `wf-recorder`; click the red dot in the bar to
stop); or copies the **text in a region** (needs `slurp`, `grim` and `tesseract`).

## Keybindings

**niri** (inside `binds { }`; these keys are free in niri's default config):

```kdl
Mod+Space hotkey-overlay-title="Apps" { spawn "asterism" "msg" "launcher"; }
Mod+O hotkey-overlay-title="Window overview" { spawn "asterism" "msg" "overview"; }
Mod+A hotkey-overlay-title="Control centre" { spawn "asterism" "msg" "control"; }
Mod+Shift+D hotkey-overlay-title="Your day" { spawn "asterism" "msg" "day"; }
Mod+D hotkey-overlay-title="Dock" { spawn "asterism" "msg" "dock"; }
Mod+N hotkey-overlay-title="Notifications" { spawn "asterism" "msg" "notifications"; }
Mod+Ctrl+V hotkey-overlay-title="Clipboard history" { spawn "asterism" "msg" "clipboard"; }
Mod+W hotkey-overlay-title="Change the wallpaper" { spawn "asterism" "msg" "wallpaper"; }
Mod+Shift+W hotkey-overlay-title="A random wallpaper" { spawn "asterism" "msg" "wallpaper" "random"; }
Mod+Shift+Slash hotkey-overlay-title="Keyboard shortcuts" { spawn "asterism" "msg" "shortcuts"; }
Mod+Alt+L hotkey-overlay-title="Lock the screen" { spawn "asterism" "msg" "lock"; }
Mod+Shift+Escape { spawn "asterism" "msg" "menu" "session"; }
```

**Hyprland** (hyprlang):

```ini
bind = SUPER, SPACE, exec, asterism msg launcher
bind = SUPER, O, exec, asterism msg overview
bind = SUPER, A, exec, asterism msg control
bind = SUPER SHIFT, D, exec, asterism msg day
bind = SUPER, N, exec, asterism msg notifications
bind = SUPER CTRL, V, exec, asterism msg clipboard
bind = SUPER, W, exec, asterism msg wallpaper
bind = SUPER ALT, L, exec, asterism msg lock
```

Volume, brightness and media keys can stay on `wpctl`, `brightnessctl` and `playerctl`:
Asterism shows the level whatever changed it. Or send them through Asterism, for example
`XF86AudioRaiseVolume allow-when-locked=true { spawn "asterism" "msg" "volume" "up"; }`.

## Configuration

Everything lives in `~/.config/asterism/config.toml`, which the Settings app writes too.
[config.example.toml](config.example.toml) documents every option. Changes apply within two
seconds, with no restart; an option you leave out keeps its default.

| Section | Covers |
|---|---|
| *(top level)* | `language`, `style`, `size`, `position`, `autohide`, `page_style`, `pages`, `font`, `icons`, `corners`, `hot_corner`, `outputs`, `song_popup` |
| `[clock]` · `[layout]` | Clock format; which modules sit left, centre and right |
| `[commands]` | Commands for settings, lock, suspend, log out, reboot, power off |
| `[notifications]` · `[notifications.apps]` | Daemon, timeouts, battery warnings; per-app rules |
| `[wallpaper]` · `[wallpaper.screens]` | Picture, video or GIF, fit, folder, rotation, transitions, live playback; a picture per screen |
| `[privacy]` | What the privacy pill shows: `microphone`, `camera`, `screen` |
| `[phone]` | The KDE Connect phone in the status icons: `enabled` |
| `[colors]` | Dark, light or by the sun; accent, colour overrides, icon and widget tinting, app colour files |
| `[modules.NAME]` | Bar items of your own: a command, how often, its icon, tooltip and clicks |
| `[launcher]` · `[weather]` · `[timers]` | Terminal and search engine; place and units; focus lengths |
| `[lock]` · `[power]` | Idle time, lock before sleep, fingerprint; dim, screens off, sleep, the lid and the power button |
| `[night_light]` | Schedule and warmth |
| `[widgets]` · `[day]` · `[pet]` | Desktop widgets and their look; the to-do folder; the pets |
| `[sky]` | What falls on the screen, its intensity, over or behind windows, settling and melting, the season |
| `[dock]` | Pinned apps, edge, hiding, size and look |
| `[blur]` | Frosted glass behind each kind of surface |

A starting point:

```toml
style = "line"            # line, frame, floating, islands or transparent
page_style = "dots"       # dots, numbers or kanji

[layout]
left = ["launcher", "pages"]
center = ["resources", "clock", "day", "weather", "media"]
right = ["tools", "tray", "status"]

[wallpaper]
image = "~/Pictures/Wallpapers/sea.jpg"   # the colours come from it
interval = 0                              # minutes between automatic changes; 0 = never

[lock]
idle = 10                 # minutes without input before locking; 0 = never

[widgets]
show = ["clock", "weather", "media"]

[dock]
pinned = ["firefox", "kitty", "org.gnome.Nautilus"]   # desktop file ids, in order
```

## Commands

`asterism msg COMMAND` drives the running shell, from keybindings and scripts;
`asterism msg help` lists everything.

| Command | Does |
|---|---|
| `launcher`, `control`, `day`, `overview`, `dashboard`, `settings`, `clipboard`, `shortcuts` `[open\|close]` | Toggle (or open / close) that panel |
| `menu NAME` | Toggle a bar menu: `calendar`, `media`, `sound`, `network`, `bluetooth`, `power`, `session`, `machine`, `traffic`, `keyboard`, `notifications`, `privacy`, `phone` |
| `notifications [clear]` · `dnd` | The notification centre, or clear it · toggle do not disturb |
| `volume up\|down [PERCENT]` · `volume mute` · `mic mute` | Change the volume and show it · mute · mute the microphone |
| `brightness up\|down [PERCENT]` · `osd volume\|brightness` | Change the brightness · show a level without changing it |
| `media play-pause\|next\|previous` | Control the player the bar follows |
| `wallpaper [open\|close]` · `wallpaper next\|previous\|random` · `wallpaper set PATH` | The picker · another picture · a given picture |
| `widgets [edit\|done]` | Arrange the desktop's widgets, or finish |
| `dock [show\|hide]` | Bring the dock out, put it away, or toggle it |
| `sky [snow\|rain\|leaves\|petals\|weather\|off]` · `sky clear` · `sky more\|less` | What falls on the screen (bare: on and off) · sweep away what lies · heavier or lighter |
| `bar arrange [on\|off]` · `bar show\|hide\|toggle` | Arrange mode for the bar · with `autohide`, bring it out or put it away |
| `night-light [on\|off]` · `awake` | Night light · keep the screen awake |
| `lock` · `power button` | Lock the screen · do what `[power] button` says |
| `screenshot [region\|screen\|window]` · `screen-text` · `record [audio]` | Capture · copy text from a region · start or stop recording |
| `timer MINUTES` · `timer pause\|cancel` · `focus` · `stopwatch [lap\|reset]` | Timers |
| `pet feed\|play\|yarn\|bed\|nobed` · `pet add [ANIMAL[:COAT]]` · `pet [N] next\|away` | The pets and their things |
| `module NAME` | Run one of your own bar items again now |
| `reload` · `ping` | Read the config again · check the shell is running |

`asterism unlock` releases the lock screen from a console (see [Troubleshooting](#troubleshooting)).

## Requirements

**Compositor:** niri, or Hyprland (Lua config or hyprlang; Asterism finds out which).

**To build:** Rust 1.88 or newer. The only system library linked is **libxkbcommon**.

**At run time** everything else is optional; a feature appears when its tools are found:

| For | Needs |
|---|---|
| Sound, per-app volume | `pactl` (PipeWire's pulse server, or PulseAudio) |
| Network, VPN, battery, power profiles | NetworkManager, UPower, power-profiles-daemon |
| Bluetooth and pairing | BlueZ |
| Lock screen · fingerprint | `unix_chkpwd` (Linux-PAM) · fprintd |
| Weather, lyrics, album covers | `curl` |
| Copying from the launcher | `wl-copy` |
| Music visualizer · pet sounds | `parec` or `pw-record` · `pw-play` or `paplay` |
| Recording · Hyprland screenshots · text capture | `wf-recorder` · `grim`, `slurp` · plus `tesseract` |
| Kanji workspaces · emoji | a CJK font · a colour emoji font |
| Video wallpapers | `ffmpeg` |
| The folder dialog in the wallpaper picker | an xdg-desktop-portal backend with a file chooser |
| Naming apps in the privacy pill | `pw-dump` (PipeWire) |
| A phone's battery, ringing it | KDE Connect (`kdeconnectd`) |

## Your data

Only these leave your machine, and only when you use the feature:

| What | Sent to | Contains |
|---|---|---|
| Weather | [Open-Meteo](https://open-meteo.com) | The city you set (or your time zone's), then its coordinates |
| Synced lyrics | [LRCLIB](https://lrclib.net) | The playing song's artist, title, album and length (`[widgets] lyrics = false` stops it) |
| Album covers | The address the player gives | Whatever the player points at |
| `?` searches in the launcher | Your search engine (`[launcher] search`) | Your question |

Nothing else is sent anywhere. Clipboard history never touches the disk, and passwords are wiped
from memory after use and never logged.

## Performance

Measured on a 1920×1200 laptop:

| | |
|---|---|
| Memory | ~27 MB resident, ~19 MB of it the program and its fonts (shared) |
| CPU at rest | ~0.3 % of one core |
| Pets | about 0.5 % of a core for each one moving, much less sitting or asleep |
| Snow on the screen | by what a frame costs: about 1.5 % of a core at 30 frames a second (3 % with the fir), rain and leaves about 5 %; nothing while hidden |
| Video wallpaper | a 1080p video at 30 fps: about ⅓ of a core in `ffmpeg` at 75 % sharpness, ⅔ at 100 %; nothing while paused |

## Troubleshooting

**Locked out?** Switch to a console (Ctrl+Alt+F3), log in, run `asterism unlock`, and switch
back.

**"Already running".** One shell runs per display; `pkill -x asterism` stops the other.

**No notification pop-ups.** Another daemon (mako, swaync, dunst, another shell) owns
notifications; stop it and restart Asterism.

**Something is missing from the bar.** Run `RUST_LOG=debug asterism` from a terminal (after
stopping the running one) to see which services and tools were found.

**A live wallpaper doesn't move.** It pauses on battery (unless allowed), while locked and when
you're away; videos need `ffmpeg`. If it looks soft, raise Settings → Wallpaper → Sharpness.

**"Choose a folder…" does nothing.** Install an xdg-desktop-portal backend with a file chooser
(gtk, gnome or kde), or set `[wallpaper] directory`.

**Blur doesn't show.** Your compositor needs ext-background-effect (niri 26 or newer); on
Hyprland use layer rules. Solid widgets hide it: lower their background in Settings → Desktop.

## Known limits

- No 802.1X (enterprise) Wi-Fi. Notification bodies are plain text, with no inline reply.
- The overview and workspace previews show maps of windows, not live thumbnails.
- Clipboard history is empty after a restart, by design.
- The wallpaper picker lists one folder at a time.
- Only English and French so far, and Settings is in English.
- The phone link is written against KDE Connect's documented interface but hasn't met a real
  phone yet.
- Live wallpapers are drawn by the processor, so a video costs more than in a GPU player.
- On niri, workspaces beyond those in use all lead to niri's one empty workspace.
- The privacy pill sees cameras opened by your own processes; on Hyprland it can't stop a share.
- Pets see the pointer only over the shell's own surfaces. The dock lives on one screen.
- Snow settles on floating windows only on niri, which doesn't say where tiled ones are
  scrolled to; the pointer sweeps drifts only over the wallpaper and the bar.

## Contributing

Bug reports and pull requests are welcome on
[GitHub](https://github.com/sanjay-np/asterism/issues). Please say which compositor and version
you use, and include `RUST_LOG=debug` output for anything that misbehaves.

```sh
cargo run --release                       # run it (stop your running shell first)
cargo test --release                      # the test suite (with a few menus compared to tests/golden)
cargo clippy --release --all-targets -- -D warnings   # as CI runs it
ASTERISM_WRITE_GOLDEN=1 cargo test --release golden    # after a change meant to alter those menus
cargo run --example fixtures -- 60        # a fake music player and tray app, for a minute
```

**Snapshot mode** renders the real interface with live data and no compositor, which is how
every picture on this page was made: `asterism --snapshot out.png` draws the bar, and
`--menu NAME`, `--panel NAME` (`wallpaper` for the whole desktop) and `--demo` (made-up
workspaces, networks and processes) draw the rest. Use it to check visual changes, and `--demo`
for anything you share.

Asterism is pure Rust on purpose: please don't add GTK, Qt or C libraries beyond libxkbcommon.

## Credits and licence

Asterism began as a rewrite of the top bar of [ETEA Shell](https://github.com/SDcold/etea-shell)
by SDcold, and its layout and much of its feature list still owe a lot to it. The frame style and
several features took cues from [cykler-caelestia](https://github.com/cykler01/cykler-caelestia).

Asterism is free software under the **GNU General Public License v3.0 or later**, the same as
ETEA (see [LICENSE](LICENSE)).

Bundled assets keep their own licences: Google Sans Flex and Poppins (SIL Open Font License,
`assets/fonts/`); Material outline icons and Material Symbols (Apache 2.0) and Phosphor (MIT),
each with its licence in `assets/icons/`; emoji names from Unicode's emoji-test.txt (Unicode
License v3, `assets/emoji-LICENSE.txt`).

Weather data by [Open-Meteo](https://open-meteo.com); lyrics by [LRCLIB](https://lrclib.net).
The wallpapers in these screenshots are abstract gradients made for this page.
