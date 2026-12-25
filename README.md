<p align="center"><img src="assets/logo/asterism.svg" alt="The Asterism mark: five stars in a W, joined by a thin line, the brightest one ringed in the accent" width="112"></p>

<h1 align="center">Asterism</h1>

<p align="center">
  <b>A quiet, complete desktop shell for niri and Hyprland, written in pure Rust.</b><br>
  Bar · launcher · dock · control centre · notifications · lock screen · widgets · wallpapers · settings, in one small program.
</p>

<p align="center">
  <a href="https://github.com/sanjay-np/asterism/actions/workflows/check.yml"><img src="https://github.com/sanjay-np/asterism/actions/workflows/check.yml/badge.svg?branch=main" alt="The state of the checks on main"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/licence-GPL--3.0--or--later-blue" alt="Licence: GPL-3.0-or-later"></a>
  <img src="https://img.shields.io/badge/Wayland-niri%20%C2%B7%20Hyprland-6e56cf" alt="Wayland: niri and Hyprland">
  <img src="https://img.shields.io/badge/Rust-2024%20edition-b7410e" alt="Rust, 2024 edition">
</p>

<p align="center">
  <img src="screenshots/readme/hero.png" alt="The Asterism desktop: the bar along the top, a clock, weather and music on the wallpaper, the control centre open on the right">
</p>

Asterism draws everything a Wayland desktop needs around your windows, in one consistent look
whose colours come from your wallpaper. It replaces the usual collection of a bar, a launcher, a
notification daemon, a lock screen and a wallpaper tool. It speaks Wayland directly, draws on the
CPU with tiny-skia, and uses no GTK, Qt or QML. [Install it with one line.](#1-install)

| | |
|---|---|
| **Compositors** | niri, and Hyprland (the Lua config of 0.55+ and older hyprlang) |
| **Footprint** | ~27 MB of memory, ~0.3 % of one core at rest |
| **Dependencies** | one system library (libxkbcommon); everything else optional, found at run time |
| **Configuration** | a Settings app, or one commented TOML file, applied live |

> **Status:** version 0.1. Used every day as a complete shell on niri. Hyprland is supported but
> tested less; reports are welcome.

## Highlights

| | |
|---|---|
| **Colour from your wallpaper** | A Material 3 scheme grown from each new wallpaper, dark, light or by the sun, for the shell and, if you like, your terminal and GTK apps |
| **A bar you arrange** | Five styles, workspaces as dots, numbers or kanji, every item movable by dragging, and items of your own from any script (Waybar's too) |
| **Everything in reach** | A launcher that also finds windows, does sums and knows emoji and SSH hosts; a dock; a window overview; clipboard history |
| **Your day** | Timers, a to-do list and notes, kept as plain Markdown files |
| **A living desktop** | Animated wallpaper changes, video and GIF wallpapers, widgets you place and size by hand, snow that settles on your windows |
| **The serious parts** | A lock screen with fingerprint, a polkit agent, Wi-Fi passwords, Bluetooth pairing, notifications, power management |
| **Know what's watching** | A privacy pill while an app uses your microphone, a camera or your screen |
| **Scriptable** | Every panel and action through `asterism msg …` |

## Contents

- **[Getting started](#getting-started):** [Install](#1-install) · [Start it](#2-start-it-with-your-session) · [Keys](#3-add-a-few-keys) · [Make it yours](#4-make-it-yours) · [Update or uninstall](#updating-and-uninstalling)
- **Tour:** [Look and feel](#look-and-feel) · [The bar](#the-bar) · [Control centre](#control-centre) · [Your day](#your-day) · [Launcher](#launcher) · [Dock](#dock) · [Window overview](#window-overview) · [The desktop](#the-desktop) · [Notifications](#notifications) · [Settings](#settings) · [Dashboard](#dashboard) · [Clipboard and shortcuts](#clipboard-and-shortcuts) · [Timers and weather](#timers-and-weather) · [Security and devices](#security-and-devices) · [Power](#power) · [Screenshots and recording](#screenshots-and-recording)
- **Reference:** [Keybindings](#keybindings) · [Configuration](#configuration) · [Commands](#commands) · [Requirements](#requirements) · [Your data](#your-data) · [Performance](#performance)
- **Help:** [Troubleshooting](#troubleshooting) · [Known limits](#known-limits) · [Contributing](#contributing) · [Credits and licence](#credits-and-licence)

## Getting started

### 1. Install

One line, as your own user (no root needed):

```sh
curl -fsSL https://raw.githubusercontent.com/sanjay-np/asterism/main/install.sh | sh
```

It installs the program to `~/.local/bin/asterism`, Settings in your app launcher, a systemd user
unit (not enabled), and a starting `~/.config/asterism/config.toml` if you have none.

On x86_64 it takes the prebuilt program from the
[latest release](https://github.com/sanjay-np/asterism/releases), made from every change to `main`.
Anywhere else it builds from source, which needs [Rust](https://rustup.rs) 1.88 or newer, git, a C
compiler and libxkbcommon's development files; the script says what's missing. It never touches
your compositor's config, and ends by printing the lines to add there.

Options go after `sh -s --`, for example `… | sh -s -- --source`:

| Option | Does |
|---|---|
| `--source` | Build from source even when a release exists |
| `--version TAG` | Install that [release](https://github.com/sanjay-np/asterism/releases) instead of the latest |
| `--prefix DIR` | Install under `DIR` instead of `~/.local` |
| `--uninstall` | Remove what it installed (add `--purge` to remove your settings too) |

<details>
<summary><b>Other ways:</b> an Arch package, or building by hand</summary>

**Arch Linux.** The repository has a PKGBUILD that builds the latest commit and installs
`/usr/bin/asterism` system-wide:

```sh
git clone https://github.com/sanjay-np/asterism.git
cd asterism/packaging/aur/asterism-git && makepkg -si
```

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

Stop your previous bar or shell from starting, then add Asterism. With the Arch package, the path
is `/usr/bin/asterism`.

**niri** (give the full path; niri may not have `~/.local/bin` on its `PATH`):

```kdl
spawn-at-startup "/home/you/.local/bin/asterism"
```

**Hyprland:** `exec-once = ~/.local/bin/asterism` (hyprlang), or `hl.exec_cmd("asterism")` in a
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
Mod+N     { spawn "asterism" "msg" "notifications"; }
```

### 4. Make it yours

Open **Settings** (the gear in the bar, or `asterism msg settings`). Every change is saved to
`~/.config/asterism/config.toml` and applied at once. Choose a wallpaper from the control centre's
Wallpaper tile, and the colours follow it.

**Coming from another shell?** If your lid switch was set to make the old shell lock, change it
to a plain `systemctl suspend`: Asterism locks before every sleep by itself.

### Updating and uninstalling

**To update**, run the install line again (it keeps your settings), then restart the shell. Apps
you started, and an open lock screen, keep running:

```sh
pkill -x asterism; setsid -f ~/.local/bin/asterism
```

**To uninstall**, run this (with `--purge` to remove your settings too), then take Asterism out of
your compositor's startup and keybindings:

```sh
curl -fsSL https://raw.githubusercontent.com/sanjay-np/asterism/main/install.sh | sh -s -- --uninstall
```

With the Arch package, run `git pull && makepkg -si` in its folder to update, and
`sudo pacman -R asterism-git` to uninstall.

## Look and feel

Asterism's look is called *hairline*: flat surfaces edged with a one-pixel outline, cards with
a soft shadow, and the accent colour used sparingly, to mark what's on.

**Colour comes from the wallpaper.** The scheme grows from the colour that stands out most in
your picture and changes with it; `[colors] accent` sets one yourself.

<p align="center"><img src="screenshots/readme/colours.png" alt="The same desktop over four wallpapers: teal, amber and pink dark schemes, and a light one"></p>

**Dark, light, or by the sun.** It's dark by default. Settings → Look → Scheme makes it light, or
light by day and dark by night (sunrise to sunset at the weather's place, or hours of your own),
and tells apps that follow the desktop's preference.

**Five bar styles:** `line` (the default), `floating`, `islands`, `transparent`, and `frame`,
which runs a thin frame round the screen and hangs menus from the bar like drawers. With
`transparent`, each item turns dark or light to suit the wallpaper behind it, as the desktop's
clock and see-through widgets do.

<p align="center"><img src="screenshots/readme/bars.png" alt="The bar in the line, floating, islands, transparent and frame styles"></p>

<p align="center"><img src="screenshots/readme/frame.png" alt="The frame style with the calendar open as a drawer" width="80%"></p>

**Workspaces** as an *asterism* (a dot each, busy ones joined by a line, the current one ringed),
as numbers, or as kanji with the current one marked by a *bōten* (傍点), the emphasis dot of
Japanese type.

<p align="center"><img src="screenshots/readme/workspaces.png" alt="Workspaces as joined dots, as numbers and as kanji"></p>

**Small choices**, all in Settings → Look: corners rounded, small or square; bar icons and widgets
*tinted* by the wallpaper (the default) or *plain*, with *accent* and *colourful* icons too; and
the language, English or French.

**Colours for your apps.** The scheme can also be written for **kitty**, **foot**, **Alacritty**
and **GTK**, as files of their own. Include the file once (Settings shows the line) and the app
follows every wallpaper change; your own configs are never edited.

**Frosted glass** is opt-in: the compositor blurs what's behind the dock, the launcher, the
overview, the wallpaper picker, the control centre, notifications and widgets. It needs the
ext-background-effect protocol (niri 26 has it); on Hyprland, use layer rules such as
`layerrule = blur, asterism-dock`.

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
| `custom/NAME` | What a [command of your own](#items-of-your-own) prints | Commands of your own | | |

<p align="center"><img src="screenshots/readme/menus-1.png" alt="The music, sound, network and weather menus"></p>
<p align="center"><img src="screenshots/readme/menus-2.png" alt="The calendar, timers, notification centre and battery menus"></p>

**Menus from the keyboard.** Arrows, Tab, Home/End and Page Up/Down move, Enter activates, ← →
nudge sliders and change months, Esc closes. Logging out, restarting and shutting down ask twice.

**Hot corners.** The top-right corner opens the control centre, the top-left one your day.

**Hiding it.** Settings → Bar → Hide it puts the bar out of sight and gives its room to windows.
Touch that edge of the screen to bring it out; it stays while one of its menus is open. Not
available with the `frame` style.

### Arranging it

Drag any item with the middle button to move it along the bar, or drop it well off the bar to take
it away. For plain left-button drags, turn on arrange mode (Settings → Bar → Arrange, or
`asterism msg bar arrange`) and press **Done** when finished. Settings → Bar → Arrangement does the
same with buttons, and brings back what you took off.

### Items of your own

A `[modules.NAME]` table and `custom/NAME` in `[layout]` put a command's output on the bar. It's
run every so often, or kept running with each line it prints shown as it comes, and clicks and the
wheel can run commands too:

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

It reads plain lines (the words, then a tooltip) or Waybar's JSON (text, tooltip, class,
percentage, which draws a ring), so most Waybar scripts work as they are. `asterism msg module
updates` runs one again at once.

### The privacy pill

While an app uses the microphone, a camera or the screen, a small pill appears before the status
icons, with one icon for each. Hover it to see which apps; click it to mute the microphone or (on
niri) stop a screen share. Settings → Bar → Privacy chooses what it watches.

<p align="center"><img src="screenshots/readme/privacy.png" alt="The privacy pill lit in the bar with microphone, camera and screen icons, and its menu: the apps using each, a switch to mute the microphone, and buttons to stop the screen shares" width="55%"></p>

### Your phone

With KDE Connect running and a phone paired, a phone icon with its charge joins the status icons
while it's in reach. Its menu rings it (to find it), pings it, or sends it what's on the clipboard.

## Control centre

**Open it:** the top-right corner, Mod+A, or `asterism msg control`. Pictured at the top of this page.

Quick tiles (Wi-Fi, VPN, Bluetooth, do not disturb, stay awake, microphone, power profile, night
light, wallpaper, settings), volume and brightness, what's playing, notifications grouped by app,
and lock, sleep, log out, restart and shut down. Arrows and Tab move from one control to the next;
Enter or Space uses it.

## Your day

**Open it:** the button beside the clock, the top-left corner, Mod+Shift+D, or `asterism msg day`.

<p align="center"><img src="screenshots/readme/day.png" alt="The day panel: date, timers, a to-do list and notes"></p>

- **Timers:** a focus session, or a 5, 10 or 25-minute countdown.
- **To do:** type a task and press Enter; click to tick it, × to remove it.
- **Notes:** click and write; Tab switches between the task field and the notes.

Both are plain files you can edit anywhere: `~/Documents/Asterism/todo.md` (a Markdown checklist)
and `notes.md`, saved as you type. What another program adds meanwhile stays. `[day] folder` moves
them.

## Launcher

**Open it:** the apps button, Mod+Space, or `asterism msg launcher`. Your apps in a paged grid, the
ones you open most in a row at the top.

<p align="center"><img src="screenshots/readme/launcher.png" alt="The launcher: a search field, a row of the most used apps, and all apps in a grid below"></p>

Search matches names, initials (`vsc` → Visual Studio Code), keywords and descriptions, putting the
apps you use most first. Windows you have open come above the apps, by title or app: Enter goes to
that window. It also understands:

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

<p align="center"><img src="screenshots/readme/dock.png" alt="The dock: the apps button, Firefox, Files, a terminal with three windows, the focused editor marked by an accent pill, an app without an icon on a quiet tile, Settings named as the pointer rests on it, and the trash" width="70%"></p>

- **Bring it out** by resting the pointer on its edge of the screen for a moment (brushing past
  doesn't count), by pushing against that edge, with Mod+D, or `asterism msg dock`. It slides away
  once the pointer isn't on it.
- **Pinned apps** keep their places; **open apps** follow, with a dot for each window.
- **Click** to go to an app (again for its next window) or start it; **middle-click** starts
  another; **right-click** lists its windows and offers pin, unpin and close.
- **Drag** to reorder, to pin an open app, or off the dock to unpin.
- The **apps button** opens the launcher; the **trash** opens, or empties from its menu.

Settings → Dock sets its edge, whether it hides, icon size, magnifying, corners, background and
the pinned apps. Turn hiding off and windows keep clear of it.

## Window overview

**Open it:** Mod+O, a right-click on the workspaces, or `asterism msg overview`. Every workspace is
a card with a map of its windows.

<p align="center"><img src="screenshots/readme/overview.png" alt="The window overview: workspaces as cards with their windows laid out"></p>

Click a window to focus it, drag it onto another card to move it, middle-click to close it, or
type to find one. Resting the pointer on a workspace in the bar shows its card alone.

## The desktop

Right-click the wallpaper for *Arrange widgets*, *Change wallpaper*, *Another wallpaper* and
*Settings*; right-click a widget for its own items too.

### Wallpapers

**Open the picker:** Mod+W, the control centre's Wallpaper tile, or `asterism msg wallpaper`. It
takes PNG, JPEG, WebP, GIF and videos; without a picture you get a quiet gradient in the scheme's
colours.

<p align="center"><img src="screenshots/readme/wallpapers.png" alt="The wallpaper picker: the folder button, a search field and kind chips over a grid of thumbnails (the current one ringed, a GIF marked), and the fill, change and play options along the foot"></p>

- **Pick** one with a click, or the arrows and Enter; **type** to find one by name.
- **Change folder** with the button under the title: your desktop's folder dialog, recent
  folders, or the ones around this one.
- **Shuffle** (Ctrl+R, or Mod+Shift+W from anywhere) picks one at random.
- **One screen or all:** with two screens or more, chips beside the search choose which one the
  picture goes to.
- **Along the foot:** how it fills the screen, how often it changes by itself, and whether moving
  ones play.

**Every change animates**, a different way each time (fade, wipe, circle, blinds, ink, pixels or
slide), or always the one you choose.

<p align="center"><img src="screenshots/readme/transitions.png" alt="Three wallpaper transitions caught halfway: ink, circle and blinds"></p>

**Live wallpapers.** A video (mp4, webm, mkv and more, through `ffmpeg`) or an animated GIF works
like any picture. It holds still behind a window covering most of the screen, on battery (unless
you allow it), while locked, and when you're away. Settings → Wallpaper → Sharpness trades detail
for CPU.

### Widgets

Small cards on the wallpaper, under your windows: a clock, the weather, a month calendar, what's
playing (with synced lyrics), a music visualizer, the machine's load, a photo frame and a sticky
note.

<p align="center"><img src="screenshots/readme/desktop.png" alt="Widgets on the desktop: clock, weather, music, visualizer, note, calendar and system load"></p>

**To arrange them**, right-click the desktop and choose *Arrange widgets*. Drag a widget to move
it, drag its sides or corners to resize it, × to remove it, the strip at the top to add more, and
Done to finish. Their background goes from solid to see-through (Settings → Desktop).

<p align="center"><img src="screenshots/readme/arrange.png" alt="Arranging widgets: frames with close buttons and a strip to add more"></p>

### Weather on the screen

Snow, rain, autumn leaves or cherry petals falling over the desktop, or whatever is falling
outside. Turn it on in Settings → Weather, or with `asterism msg sky snow`.

<p align="center"><img src="screenshots/readme/weather.png" alt="Left: snow falling on a drift with a decorated fir, a snowball in flight. Right: autumn leaves heaped along the foot of the screen, with a lantern and a ghost"></p>

- **It settles** along the foot of the screen, on the dock and on windows' tops, slides off a
  window you move, and thaws away slowly.
- **Play with it** over the wallpaper: the pointer pushes snow aside and sweeps drifts, a click
  puffs it about, and a drag let go throws a snowball (or a handful of leaves).
- **From a few flakes to a blizzard:** the intensity is in Settings, or `asterism msg sky more` and
  `less`. It can also stay behind your windows.
- **The season:** a decorated fir and far-off fireworks from December 1 to January 8, lanterns and
  ghosts at Halloween. `[sky] season = "off"` leaves them out.

### Night light

Warmer colours through the compositor's gamma control, from the control centre or on a schedule
(sunset to sunrise, or set times).

## Notifications

Asterism is your **notification daemon** unless another one is running. Pop-ups show pictures and
action buttons; the notification centre (the bell, or Mod+N) has *do not disturb* and *clear all*;
per-app rules can keep an app quiet or drop its notifications.

<p align="center"><img src="screenshots/readme/cards.png" alt="Notification pop-ups, the new-song card, a workspace preview and the desktop menu"></p>

The shell adds a few of its own: when the battery runs low, is nearly empty, or is full on the
charger; a card when the song changes; and a small level for volume, brightness and
keyboard-layout changes, whatever made them.

<p align="center"><img src="screenshots/readme/osd.png" alt="The volume level"></p>

## Settings

**Open it:** the gear in the bar, the control centre's Settings tile, or `asterism msg settings`.

<p align="center"><img src="screenshots/readme/settings.png" alt="The Settings window on its Look page"></p>

An ordinary window with a page for each part of the shell; type anywhere to search them all.
Changes are written to `config.toml` at once, keeping your comments. For window rules, its app id
is `asterism-settings`.

## Dashboard

**Open it:** click the CPU or memory ring, or `asterism msg dashboard`.

<p align="center"><img src="screenshots/readme/dashboard.png" alt="The dashboard: graphs, disks and running processes, with an End button on the row under the pointer"></p>

Graphs of processor, memory, graphics and network, how full each disk is, and what's running.
Click the *CPU* or *Memory* heading to sort by it. *End* appears on the row under the pointer, asks
twice, and is offered for your own processes only.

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
temperature in the bar, the details and the days ahead in its menu.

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
battery: the screens **dim** (a laptop's backlight goes down, other screens get a dark veil), then
**lock**, turn **off**, and the machine **sleeps** (not while music plays). Any input brings the
screens back. A playing video or *Stay awake* holds all of it off.

The lid (on battery, plugged in, or with another screen attached) and the power button can be
left to the system or given an action of their own: sleep, lock, the session menu, shut down or
nothing. The button also needs its key bound; in niri:

```kdl
XF86PowerOff allow-when-locked=true { spawn "asterism" "msg" "power" "button"; }
```

## Screenshots and recording

The tools' screenshot button takes a **screenshot** of a region, the screen or a window; starts a
**recording**, with or without sound (needs `wf-recorder`; click the red dot in the bar to
stop); or copies the **text in a region** (needs `slurp`, `grim` and `tesseract`).

## Keybindings

**niri** (inside `binds { }`). niri refuses a key that's bound twice, so first take out these lines
of its default config, or choose other keys here: `Mod+D` (fuzzel), `Mod+O` (its overview), `Mod+W`
(tabbed columns), `Mod+Shift+Slash` (its own shortcut sheet) and `Super+Alt+L` (swaylock).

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
Mod+Shift+Escape hotkey-overlay-title="Session menu" { spawn "asterism" "msg" "menu" "session"; }
```

**Hyprland** (hyprlang):

```ini
bind = SUPER, SPACE, exec, asterism msg launcher
bind = SUPER, O, exec, asterism msg overview
bind = SUPER, A, exec, asterism msg control
bind = SUPER SHIFT, D, exec, asterism msg day
bind = SUPER, D, exec, asterism msg dock
bind = SUPER, N, exec, asterism msg notifications
bind = SUPER CTRL, V, exec, asterism msg clipboard
bind = SUPER, W, exec, asterism msg wallpaper
bind = SUPER SHIFT, W, exec, asterism msg wallpaper random
bind = SUPER SHIFT, slash, exec, asterism msg shortcuts
bind = SUPER ALT, L, exec, asterism msg lock
bind = SUPER SHIFT, Escape, exec, asterism msg menu session
```

If a key does nothing, your compositor may not have `~/.local/bin` on its `PATH`: give the full
path to `asterism`.

Volume, brightness and media keys can stay on `wpctl`, `brightnessctl` and `playerctl`:
Asterism shows the level whatever changed it. Or send them through Asterism, for example
`XF86AudioRaiseVolume allow-when-locked=true { spawn "asterism" "msg" "volume" "up"; }`.

## Configuration

Everything lives in `~/.config/asterism/config.toml`, which the Settings app writes too.
**[config.example.toml](config.example.toml) documents every option.** Changes apply within two
seconds, with no restart; an option you leave out keeps its default.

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

| Section | Covers |
|---|---|
| *(top level)* | `language`, `style`, `size`, `position`, `autohide`, `page_style`, `pages`, `font`, `icons`, `corners`, `hot_corner`, `outputs`, `song_popup` |
| `[clock]` · `[layout]` | Clock format; which modules sit left, centre and right |
| `[modules.NAME]` | Bar items of your own: a command, how often, its icon, tooltip and clicks |
| `[colors]` · `[blur]` | Dark, light or by the sun; accent, overrides, tinting, app colour files; frosted glass |
| `[wallpaper]` · `[wallpaper.screens]` | Picture, video or GIF, fit, folder, rotation, transitions, live playback; a picture per screen |
| `[widgets]` · `[sky]` | Desktop widgets and their look; what falls on the screen, how hard, and the season |
| `[dock]` · `[launcher]` | Pinned apps, edge, hiding, size and look; terminal and search engine |
| `[notifications]` · `[notifications.apps]` | Daemon, timeouts, battery warnings; per-app rules |
| `[lock]` · `[power]` · `[night_light]` | Idle time, fingerprint; dim, screens off, sleep, lid and power button; schedule and warmth |
| `[day]` · `[timers]` · `[weather]` | The to-do folder; focus lengths; place and units |
| `[privacy]` · `[phone]` | What the privacy pill watches; the KDE Connect phone |
| `[commands]` | Commands for settings, lock, suspend, log out, reboot, power off |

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
| `wallpaper screen NAME [PATH]` | Give one screen its own picture, or the main one again |
| `widgets [edit\|done]` | Arrange the desktop's widgets, or finish |
| `dock [show\|hide]` | Bring the dock out, put it away, or toggle it |
| `sky [snow\|rain\|leaves\|petals\|weather\|off]` · `sky clear` · `sky more\|less` | What falls on the screen (bare: on and off) · sweep away what lies · heavier or lighter |
| `bar arrange [on\|off]` · `bar show\|hide\|toggle` | Arrange mode for the bar · with `autohide`, bring it out or put it away |
| `module NAME` | Run one of your own bar items again now |
| `night-light [on\|off]` · `awake` | Night light · keep the screen awake |
| `lock` · `power button` | Lock the screen · do what `[power] button` says |
| `screenshot [region\|screen\|window]` · `screen-text` · `record [audio]` | Capture · copy text from a region · start or stop recording |
| `timer MINUTES` · `timer pause\|cancel` · `focus` · `stopwatch [lap\|reset]` | Timers |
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
| Copying from the launcher, the colour picker and captured text | `wl-copy` |
| Music visualizer | `parec` or `pw-record` |
| Video wallpapers | `ffmpeg` |
| Recording · text capture | `wf-recorder` · `grim`, `slurp` and `tesseract` |
| Screenshots · colour picker, on Hyprland | `grim`, `slurp` · `hyprpicker` |
| Kanji workspaces · emoji | a CJK font · a colour emoji font |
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
| Weather on the screen | worked out from the cost of a frame, at 30 a second: snow about 1.5 % of a core (3 % with the fir), rain and leaves about 5 %; nothing while hidden |
| Video wallpaper | a 1080p video at 30 fps: about ⅓ of a core in `ffmpeg` at 75 % sharpness, ⅔ at 100 %; nothing while paused |

## Troubleshooting

**Locked out?** Switch to a console (Ctrl+Alt+F3), log in, run `asterism unlock`, and switch
back.

**niri reports a "duplicate keybind".** The key is bound twice. Take out niri's own line
for it, or choose another key (see [Keybindings](#keybindings)).

**"Already running".** One shell runs per display; `pkill -x asterism` stops the other.

**No notification pop-ups.** Another daemon (mako, swaync, dunst, another shell) owns
notifications; stop it and restart Asterism.

**Something is missing from the bar.** Run `RUST_LOG=debug asterism` from a terminal (after
stopping the running one) to see which services and tools were found.

**A live wallpaper doesn't move.** It pauses behind a window covering most of the screen, on
battery (unless allowed), while locked and when you're away; videos need `ffmpeg`. If it looks
soft, raise Settings → Wallpaper → Sharpness.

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
- The dock lives on one screen.
- On niri, snow settles on floating windows only: niri doesn't say where tiled ones are scrolled
  to. The pointer sweeps drifts only over the wallpaper, widgets and the bar.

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
Weather data by [Open-Meteo](https://open-meteo.com); lyrics by [LRCLIB](https://lrclib.net). The
wallpapers in these screenshots are abstract gradients made for this page.

Asterism is free software under the **GNU General Public License v3.0 or later**, the same as
ETEA (see [LICENSE](LICENSE)). Bundled assets keep their own licences: Google Sans Flex and Poppins
(SIL Open Font License, `assets/fonts/`); Material outline icons and Material Symbols (Apache 2.0)
and Phosphor (MIT), each with its licence in `assets/icons/`; emoji names from Unicode's
emoji-test.txt (Unicode License v3, `assets/emoji-LICENSE.txt`).
