//! The Wayland side: one layer-shell surface per output for the bar, an xdg popup for the open
//! menu, the pointer, and the loop that ties services, timers and drawing together.

use crate::bar::{self, Layout};
use crate::config::{self, BarStyle, Config, Tool};
use crate::model::{Command, Model, Notification, Update};
use crate::popups::{self, Kind};
use crate::render::Painter;
use crate::render::text::Font;
use crate::theme::Theme;
use crate::ui::{Action, Animator, Ease, Piece, Prim, Slider};
use smithay_client_toolkit::{
    compositor::{CompositorHandler, CompositorState, FrameCallbackData, Region},
    delegate_registry,
    dispatch2::Dispatch2,
    output::{OutputHandler, OutputState},
    reexports::{
        calloop::{
            self, EventLoop, LoopHandle,
            timer::{TimeoutAction, Timer},
        },
        calloop_wayland_source::WaylandSource,
        client::{
            Connection, Proxy, QueueHandle,
            globals::registry_queue_init,
            protocol::{wl_keyboard, wl_output, wl_pointer, wl_seat, wl_shm, wl_surface},
        },
        protocols::wp::{
            cursor_shape::v1::client::wp_cursor_shape_device_v1::{Shape, WpCursorShapeDeviceV1},
            fractional_scale::v1::client::{
                wp_fractional_scale_manager_v1::WpFractionalScaleManagerV1,
                wp_fractional_scale_v1::{self, WpFractionalScaleV1},
            },
            idle_inhibit::zv1::client::{zwp_idle_inhibit_manager_v1::ZwpIdleInhibitManagerV1, zwp_idle_inhibitor_v1::ZwpIdleInhibitorV1},
            viewporter::client::{wp_viewport::WpViewport, wp_viewporter::WpViewporter},
        },
        protocols::xdg::shell::client::xdg_positioner,
    },
    registry::{ProvidesRegistryState, RegistryState},
    registry_handlers,
    seat::{
        Capability, SeatHandler, SeatState,
        keyboard::{KeyEvent, KeyboardHandler, Modifiers, RawModifiers},
        pointer::{PointerEvent, PointerEventKind, PointerHandler, cursor_shape::CursorShapeManager},
    },
    shell::{
        WaylandSurface,
        wlr_layer::{Anchor, KeyboardInteractivity, Layer, LayerShell, LayerShellHandler, LayerSurface, LayerSurfaceConfigure},
        xdg::{
            XdgPositioner, XdgShell,
            popup::{Popup, PopupConfigure, PopupHandler},
        },
    },
    shm::{Shm, ShmHandler, slot::SlotPool},
};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime};
use tiny_skia::{Pixmap, PixmapPaint, Transform};
use tokio::sync::mpsc::UnboundedSender;

const BTN_LEFT: u32 = 0x110;
const BTN_RIGHT: u32 = 0x111;
const BTN_MIDDLE: u32 = 0x112;

/// The keys a menu answers to (sctk's key symbols are mapped onto these).
mod key {
    pub const ESC: u32 = 1;
    pub const BACKSPACE: u32 = 14;
    pub const TAB: u32 = 15;
    pub const ENTER: u32 = 28;
    pub const SPACE: u32 = 57;
    pub const KP_ENTER: u32 = 96;
    pub const HOME: u32 = 102;
    pub const UP: u32 = 103;
    pub const PAGE_UP: u32 = 104;
    pub const LEFT: u32 = 105;
    pub const RIGHT: u32 = 106;
    pub const END: u32 = 107;
    pub const DOWN: u32 = 108;
    pub const PAGE_DOWN: u32 = 109;
}

/// Room around a menu's card for the halos of its stars.
pub const POPUP_MARGIN: f32 = 14.0;

mod arrange;
mod autohide;
mod backdrop;
mod blur;
mod catcher;
mod clipboard;
mod day;
mod desk;
mod dock;
mod fade;
mod idle;
mod live;
mod night;
mod overview;
mod peek;
mod pet;
mod power;
mod shell;
mod sky;
mod timer;
mod wallpaper;
mod wifi;
mod act;
mod handlers;
mod pointer;
mod render;
pub use render::{render_bar, render_popup};
use render::*;
use backdrop::{Backdrop, Edge, Painted};
pub use shell::preview;

/// The desktop's widgets drawn into an offscreen surface, for snapshots.
pub fn render_desk_snapshot(surf: &mut Surf, pieces: Vec<Piece>, painter: &mut Painter, theme: &Theme, background: Option<crate::theme::Rgba>) {
    for _ in 0..2 {
        surf.begin_frame();
        shell::render_panel(surf, pieces.clone(), painter, theme, background, 0.0);
        // Past the fade-in
        std::thread::sleep(Duration::from_millis(350));
    }
}
use shell::{Panel, PanelKind, Toast};
/// Text sliding by moves this many pixels a second.
const MARQUEE_SPEED: f32 = 33.0;

/// For protocol objects that never send anything.
pub struct Silent;

impl<I: Proxy> Dispatch2<I, App> for Silent {
    fn event(&self, _: &mut App, _: &I, _: I::Event, _: &Connection, _: &QueueHandle<App>) {}
}

/// Tells a surface the scale its output prefers, in 120ths.
pub struct ScaleData(wl_surface::WlSurface);

impl Dispatch2<WpFractionalScaleV1, App> for ScaleData {
    fn event(&self, app: &mut App, _: &WpFractionalScaleV1, event: wp_fractional_scale_v1::Event, _: &Connection, _: &QueueHandle<App>) {
        if let wp_fractional_scale_v1::Event::PreferredScale { scale } = event
            && let Some(surf) = app.surf_mut(&self.0)
            && surf.scale120 != scale
        {
            surf.scale120 = scale;
            surf.dirty = true;
        }
    }
}

/// What every surface the bar draws on has: its size and scale, its pieces, and the pointer on it.
pub struct Surf {
    id: u32,
    wl: Option<wl_surface::WlSurface>,
    viewport: Option<WpViewport>,
    _fractional: Option<WpFractionalScaleV1>,
    scale120: u32,
    int_scale: i32,
    w: f32,
    h: f32,
    configured: bool,
    dirty: bool,
    frame_pending: bool,
    wants_frames: bool,
    anim: Animator,
    pieces: Vec<Piece>,
    hovered: Option<String>,
    pressed: Option<String>,
    pointer: Option<(f32, f32)>,
    /// A star under the pointer: where it is and whose window it is.
    target: Option<(f32, String, String)>,
    /// The piece the keyboard is on, in a menu.
    focus: Option<String>,
    /// In a menu that scrolls, the band of it that shows (top and bottom).
    visible: Option<(f32, f32)>,
    /// The last frame, so a frame where little changed only paints that little.
    last: Option<LastFrame>,
    /// Buffers sent before, each with what changed since it was last written: once the
    /// compositor lets go of one, it only needs that part brought up to date.
    buffers: Vec<(smithay_client_toolkit::shm::slot::Buffer, Option<Damage>)>,
    /// A big surface's own buffer pool (see `BIG_BUFFER`), and what makes one.
    own_pool: Option<SlotPool>,
    shm: Option<wl_shm::WlShm>,
}

/// What each piece looked like and where, last time.
#[derive(PartialEq)]
struct Entry {
    key: String,
    hash: u64,
    bounds: (i32, i32, i32, i32),
    look: (u32, u32),
}

struct LastFrame {
    canvas: Pixmap,
    entries: Vec<Entry>,
    stars: Vec<(i32, i32, i32)>,
}

/// A rectangle of pixels on a canvas: x, y, width, height.
type Damage = (i32, i32, i32, i32);

fn union(a: Option<Damage>, b: Damage) -> Damage {
    match a {
        None => b,
        Some(a) => {
            let (x0, y0) = (a.0.min(b.0), a.1.min(b.1));
            let (x1, y1) = ((a.0 + a.2).max(b.0 + b.2), (a.1 + a.3).max(b.1 + b.3));
            (x0, y0, x1 - x0, y1 - y0)
        }
    }
}

fn overlaps(a: Damage, b: Damage) -> bool {
    a.0 < b.0 + b.2 && b.0 < a.0 + a.2 && a.1 < b.1 + b.3 && b.1 < a.1 + a.3
}

/// Where a piece's picture lands on the canvas, glow and growth included.
fn bounds(piece: &Piece, lift: f32, shift_y: f32, scale: f32) -> Damage {
    let room = piece.pad + if piece.glow { crate::render::GLOW_ROOM } else { 0.0 };
    let (cx, cy) = (piece.x + piece.w / 2.0, piece.y + piece.h / 2.0 + shift_y);
    let (hw, hh) = ((piece.w / 2.0 + room) * lift.max(1.0), (piece.h / 2.0 + room) * lift.max(1.0));
    let x0 = ((cx - hw) * scale).floor() as i32 - 2;
    let y0 = ((cy - hh) * scale).floor() as i32 - 2;
    let x1 = ((cx + hw) * scale).ceil() as i32 + 2;
    let y1 = ((cy + hh) * scale).ceil() as i32 + 2;
    (x0, y0, x1 - x0, y1 - y0)
}

impl Surf {
    /// A surface that only exists in memory, for snapshots.
    pub fn offscreen(w: f32, h: f32, scale: f32) -> Surf {
        Surf {
            id: 0,
            wl: None,
            viewport: None,
            _fractional: None,
            scale120: (scale * 120.0).round() as u32,
            int_scale: 1,
            w,
            h,
            configured: true,
            dirty: true,
            frame_pending: false,
            wants_frames: false,
            anim: Animator::new(),
            pieces: Vec::new(),
            hovered: None,
            pressed: None,
            pointer: None,
            target: None,
            focus: None,
            visible: None,
            last: None,
            buffers: Vec::new(),
            own_pool: None,
            shm: None,
        }
    }

    pub fn canvas(&self) -> Option<Pixmap> {
        self.last.as_ref().map(|l| l.canvas.clone())
    }

    pub fn begin_frame(&mut self) {
        self.anim.begin();
    }

    pub fn focus_for_snapshot(&mut self, key: Option<String>) {
        self.focus = key;
    }

    pub fn hover_for_snapshot(&mut self, key: Option<String>) {
        self.hovered = key;
    }

    fn is(&self, wl: &wl_surface::WlSurface) -> bool {
        self.wl.as_ref() == Some(wl)
    }

    fn scale(&self) -> f32 {
        if self.scale120 > 0 { self.scale120 as f32 / 120.0 } else { self.int_scale.max(1) as f32 }
    }

    fn hit(&self, x: f32, y: f32) -> Option<&Piece> {
        // What has scrolled out of a menu can't be clicked
        if let Some((top, bottom)) = self.visible
            && (y < top || y > bottom)
        {
            return None;
        }
        self.pieces.iter().rev().find(|p| {
            let interactive = !p.actions.is_empty() || p.label.is_some() || !p.targets.is_empty() || p.blocks;
            interactive && p.contains(x, y, if p.highlight { 0.0 } else { 5.0 })
        })
    }
}

struct BarSurface {
    surf: Surf,
    layer: LayerSurface,
    output: wl_output::WlOutput,
    output_name: String,
    /// The output's height, logical pixels: how tall a menu can grow.
    output_height: f32,
    /// And its width, to find the frame's corners.
    output_width: f32,
    /// Where its items were last drawn: what a carried item is dropped by.
    placed: bar::Placed,
    /// With `autohide`: wanted out (the pointer came, or `msg bar show`) …
    out: bool,
    /// … the pointer is on it …
    inside: bool,
    /// … only the newest wait to go in counts …
    hide_gen: u64,
    /// … and whether it's out as last set (its pointer strip and its drawing follow this).
    revealed: bool,
}

/// Which surface a slider is being dragged on.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum DragOn {
    Popup,
    Control,
}

struct Drag {
    key: String,
    slider: Slider,
    max: f32,
    left: f32,
    width: f32,
    sent: Instant,
    value: f32,
}

/// A piece of a menu the keyboard can reach, where it sits in the menu's content.
struct Focusable {
    key: String,
    y: f32,
    h: f32,
    left: Option<Action>,
    drag: Option<(Slider, f32)>,
}

/// How far a menu has scrolled, how tall its content is and how much of it shows.
#[derive(Clone, Copy)]
pub struct Scroll {
    pub offset: f32,
    pub content: f32,
    pub view: f32,
}

struct PopupSurface {
    /// Before the popup (fields drop in order): its blur object goes first.
    blur: blur::Blur,
    surf: Surf,
    popup: Popup,
    kind: Kind,
    parent: u32,
    anchor: (i32, i32, i32, i32),
    state: popups::State,
    /// Where the content is scrolled to (the target; the drawing glides there).
    scroll: f32,
    content_h: f32,
    view_h: f32,
    focusables: Vec<Focusable>,
    /// Where the compositor put it, from the bar's corner (x, y, width, height).
    placed: Option<(i32, i32, i32, i32)>,
}

impl PopupSurface {
    fn max_scroll(&self) -> f32 {
        (self.content_h - self.view_h).max(0.0)
    }

    fn scroll_to(&mut self, offset: f32) {
        let offset = offset.clamp(0.0, self.max_scroll());
        if (offset - self.scroll).abs() > 0.1 {
            self.scroll = offset;
            self.surf.dirty = true;
        }
    }

    /// Scrolls just enough for a piece of the content to show whole.
    fn reveal(&mut self, y: f32, h: f32) {
        let margin = 10.0;
        if y - margin < self.scroll {
            self.scroll_to(y - margin);
        } else if y + h + margin > self.scroll + self.view_h {
            self.scroll_to(y + h + margin - self.view_h);
        }
    }
}

pub struct App {
    registry: RegistryState,
    seat_state: SeatState,
    outputs: OutputState,
    compositor: CompositorState,
    layer_shell: LayerShell,
    xdg: XdgShell,
    shm: Shm,
    pool: SlotPool,
    cursor_shapes: Option<CursorShapeManager>,
    fractional: Option<WpFractionalScaleManagerV1>,
    viewporter: Option<WpViewporter>,
    qh: QueueHandle<App>,
    handle: LoopHandle<'static, App>,
    seat: Option<wl_seat::WlSeat>,
    pointer: Option<wl_pointer::WlPointer>,
    cursor: Option<WpCursorShapeDeviceV1>,
    /// The pointer's own motion, for drags (a widget, the pet): the manager, and ours.
    relative_manager: smithay_client_toolkit::seat::relative_pointer::RelativePointerState,
    relative: Option<smithay_client_toolkit::reexports::protocols::wp::relative_pointer::zv1::client::zwp_relative_pointer_v1::ZwpRelativePointerV1>,
    cursor_shape: Option<Shape>,
    enter_serial: u32,
    scroll: f64,
    keyboard: Option<wl_keyboard::WlKeyboard>,
    shift: bool,
    modifiers: smithay_client_toolkit::seat::keyboard::Modifiers,
    /// The launcher, the notification pop-ups and the level, when they show.
    panels: Vec<Panel>,
    toasts: Vec<Toast>,
    toasts_hovered: bool,
    osd: Option<(crate::cards::Level, u64)>,
    osd_generation: u64,
    launcher: crate::launcher::Launcher,
    /// The wallpaper changer, while it's open; when the picture last changed.
    picker: Option<crate::wallpapers::Picker>,
    /// The desktop's folder dialog is up; inside, what was set in the picker if it was asked
    /// from there (it comes back after the dialog, as it was).
    folder_asked: Option<Option<crate::wallpapers::Kept>>,
    /// The picture the colours grew from (or are growing from now, on the services thread);
    /// none when they come from an accent or the default.
    grown_from: Option<crate::palette::Picture>,
    /// The colour-scheme preference last told to apps (`tell_colour_scheme`): none yet.
    told_scheme: Option<bool>,
    /// The keyboard shortcuts sheet, while it's open.
    sheet: Option<crate::shortcuts::Sheet>,
    /// The dashboard, while it's open.
    dashboard: Option<crate::dashboard::Dashboard>,
    /// The settings app, while it's open.
    settings: Option<crate::settings::Settings>,
    /// A wifi network asking for its password.
    wifi: Option<wifi::WifiAsk>,
    /// A Bluetooth pairing question, and what's been typed for it.
    pair: Option<(crate::model::Pairing, String)>,
    /// The window overview, while it's open.
    overview: Option<crate::overview::Overview>,
    /// Desktop widgets: a surface per output, where each widget stands, and one being moved.
    desks: Vec<desk::Desk>,
    widget_places: HashMap<String, crate::widgets::Place>,
    /// How each widget came out when last laid out (its size as built, its scale).
    widget_fits: HashMap<String, crate::widgets::Fit>,
    /// The to-do list has been asked for once, for the bar's day button.
    day_asked: bool,
    widget_drag: Option<desk::WidgetDrag>,
    /// The widgets are being arranged (the desks raised above the windows, with the editor).
    desk_edit: bool,
    /// The visualizer's capture is running.
    spectrum_on: bool,
    /// The surface the keyboard is on, of ours.
    keyboard_on: Option<wl_surface::WlSurface>,
    /// The desktop's right-click menu, while it's open.
    desk_menu: Option<desk::DeskMenu>,
    /// Pictures the photo frame was asked to skip.
    photo_step: u64,
    /// The song last seen playing (player, artist, title), and the card for a new one.
    last_track: Option<String>,
    song_generation: u64,
    /// When the shell started: songs already playing then aren't news.
    started: Instant,
    /// The pet, its timer running, whether you've been away a minute (and the watch that
    /// says so), and where the pointer was last seen on its output.
    pets: Vec<pet::PetSurface>,
    /// The workspace card under a page dot, and the dot it's waiting on (workspace, bar, x).
    peek: Option<peek::Peek>,
    peek_wait: Option<(i64, usize, f32)>,
    dock: dock::DockState,
    /// Bluetooth devices already warned about running low (by path).
    bt_warned: HashSet<String>,
    /// What has been said about the battery (low, critical, full).
    battery_watch: crate::power::BatteryWatch,
    /// Panels just closed, fading out.
    fading: Vec<fade::Fading>,
    /// Under a menu opened by a keybind: a click on it is a click beside the menu.
    catcher: Option<catcher::Catcher>,
    /// What falls on each screen (`app/sky.rs`).
    skies: Vec<sky::SkySurface>,
    sky_timer: bool,
    /// Held still: locked, or on battery when it mustn't run there.
    sky_held: bool,
    /// Where the pointer was last seen, for sweeping drifts.
    sky_seen: Option<(wl_output::WlOutput, (f32, f32), Instant)>,
    /// The kind before it was turned off (`msg sky` turns it back on).
    sky_last: Option<String>,
    /// The pointer is over the shell's own surfaces now (the wallpaper, a widget, the bar), so
    /// resting still, snow can settle on it.
    sky_over: bool,
    /// A left press on the wallpaper: where, and the pointer's way since (to throw from).
    sky_press: Option<sky::Press>,
    pet_timer: bool,
    pet_idle: bool,
    pet_idle_watch: Option<smithay_client_toolkit::reexports::protocols::ext::idle_notify::v1::client::ext_idle_notification_v1::ExtIdleNotificationV1>,
    pet_pointer: Option<((f32, f32), Instant)>,
    /// The pet's bowl and ball, while they're out.
    props: Vec<pet::Prop>,
    /// When the props last moved on (they have their own clock).
    props_stepped: Instant,
    /// The clipboard: the compositor's data-control, our device on the seat, the selection we
    /// offer (when one was chosen from the history), the picker, and where reads come back.
    clip_manager: Option<smithay_client_toolkit::reexports::protocols::ext::data_control::v1::client::ext_data_control_manager_v1::ExtDataControlManagerV1>,
    clip_device: Option<smithay_client_toolkit::reexports::protocols::ext::data_control::v1::client::ext_data_control_device_v1::ExtDataControlDeviceV1>,
    clip_source: Option<smithay_client_toolkit::reexports::protocols::ext::data_control::v1::client::ext_data_control_source_v1::ExtDataControlSourceV1>,
    clip_picker: Option<crate::clipboard::Picker>,
    clip_sender: calloop::channel::Sender<clipboard::ClipRead>,
    /// Idle: the compositor's notifier, and the notification for our timeout (with its minutes).
    idle_notifier: Option<smithay_client_toolkit::reexports::protocols::ext::idle_notify::v1::client::ext_idle_notifier_v1::ExtIdleNotifierV1>,
    /// Blur behind surfaces (ext-background-effect), and whether the compositor says it can.
    blur_effects: Option<wayland_protocols::ext::background_effect::v1::client::ext_background_effect_manager_v1::ExtBackgroundEffectManagerV1>,
    blur_capable: bool,
    /// The steps taken while you're away, each with its wait (ms) and its watch (`app/idle.rs`).
    idle_watches: Vec<(crate::power::Step, u32, smithay_client_toolkit::reexports::protocols::ext::idle_notify::v1::client::ext_idle_notification_v1::ExtIdleNotificationV1)>,
    /// Dimmed (and the veils over screens with no backlight), the screens turned off by us, and
    /// which of the lid and the power button logind was last told the shell holds.
    dimmed: bool,
    veils: Vec<power::Veil>,
    screens_off: bool,
    power_keys: Option<(bool, bool)>,
    /// Night light: the compositor's gamma controls, one per output; a hand on the switch, and
    /// what the schedule said last.
    gamma_manager: Option<smithay_client_toolkit::reexports::protocols_wlr::gamma_control::v1::client::zwlr_gamma_control_manager_v1::ZwlrGammaControlManagerV1>,
    gammas: Vec<night::Gamma>,
    /// Some screen's colours are held by another program: don't keep asking.
    gamma_refused: bool,
    night_forced: Option<bool>,
    night_scheduled: Option<bool>,
    wallpaper_changed: Instant,
    /// The slider being dragged, and where.
    drag: Option<(DragOn, Drag)>,
    /// Moving the bar's items: arrange mode, and the item carried on one bar (by its index).
    bar_arrange: bar::Arranging,
    bar_carry: Option<arrange::Carrying>,
    /// What's typed in polkit's dialog, and for which request.
    password: crate::model::Secret,
    auth_cookie: Option<String>,
    /// What the control centre remembers while open (an armed button, a slider being dragged).
    control_state: popups::State,
    /// What the day panel remembers while open (the month shown, the field being typed in).
    day_state: popups::State,
    /// When the to-do list or notes last changed and haven't been written yet.
    day_dirty: Option<Instant>,
    /// The day as its files last had it (read or written): what changed here is told from it.
    day_base: crate::day::Day,
    /// It's being written: the next write waits for this one's answer.
    day_saving: bool,
    /// The last write failed: tried again now and then.
    day_failed: bool,
    idle_inhibit: Option<ZwpIdleInhibitManagerV1>,
    /// Holds the screen awake, on the bar with this id.
    inhibitor: Option<(ZwpIdleInhibitorV1, u32)>,

    bars: Vec<BarSurface>,
    /// The wallpapers, one per output.
    backdrops: Vec<Backdrop>,
    /// The frame's left, right and far edges, three per output.
    edges: Vec<Edge>,
    /// Where painted wallpapers come back.
    painted: calloop::channel::Sender<Painted>,
    /// Where live wallpapers' frames come (`app/live.rs`), the last player's number, and what
    /// holds them still: you away (with its idle watch), the lock, and since when.
    live_frames: calloop::channel::Sender<crate::live::Frame>,
    next_player: u64,
    live_away: bool,
    live_locked: bool,
    live_held_since: Option<Instant>,
    live_idle_watch: Option<(smithay_client_toolkit::reexports::protocols::ext::idle_notify::v1::client::ext_idle_notification_v1::ExtIdleNotificationV1, u32)>,
    popup: Option<PopupSurface>,
    next_id: u32,

    config_path: PathBuf,
    config_stamp: Option<SystemTime>,
    config: Config,
    theme: Theme,
    tools: Vec<Tool>,
    model: Model,
    painter: Painter,
    commands: UnboundedSender<Command>,
    requested: HashSet<String>,
    marquee: HashMap<String, f32>,
    marquee_at: Instant,
    marquee_timer: bool,
    last_minute: String,
    /// The wallpaper's last animation, so the next one is another.
    last_transition: Option<&'static str>,
}

fn stamp(path: &PathBuf) -> Option<SystemTime> {
    std::fs::metadata(path).and_then(|m| m.modified()).ok()
}

/// The tools for this config: its own, or ones that suit the compositor; those that can't run are left out.
pub fn tools_for(config: &Config, can_inhibit: bool) -> Vec<Tool> {
    let niri = crate::services::detect_compositor() == crate::model::CompositorKind::Niri;
    let tools = config.tools.clone().unwrap_or_else(|| config::default_tools(niri));
    tools
        .into_iter()
        .filter(|tool| !tool.kind.is_empty() || (config::command_available(&tool.command) && crate::render::icon_svg(&tool.icon, &config.icons).is_some()))
        .filter(|tool| tool.kind != "awake" || can_inhibit || config::command_available("systemd-inhibit"))
        .collect()
}

impl App {
    fn surf_mut(&mut self, wl: &wl_surface::WlSurface) -> Option<&mut Surf> {
        if let Some(popup) = self.popup.as_mut()
            && popup.surf.is(wl)
        {
            return Some(&mut popup.surf);
        }
        if let Some(panel) = self.panels.iter_mut().find(|p| p.surf.is(wl)) {
            return Some(&mut panel.surf);
        }
        if let Some(fading) = self.fading.iter_mut().find(|f| f.panel.surf.is(wl)) {
            return Some(&mut fading.panel.surf);
        }
        if let Some(backdrop) = self.backdrops.iter_mut().find(|b| b.surf.is(wl)) {
            return Some(&mut backdrop.surf);
        }
        if let Some(edge) = self.edges.iter_mut().find(|e| e.surf.is(wl)) {
            return Some(&mut edge.surf);
        }
        if let Some(surf) = self.desks.iter_mut().find_map(|d| d.surf_mut(wl)) {
            return Some(surf);
        }
        if let Some(peek) = self.peek.as_mut().filter(|p| p.surf.is(wl)) {
            return Some(&mut peek.surf);
        }
        if let Some(pet) = self.pets.iter_mut().find(|p| p.surf.is(wl)) {
            return Some(&mut pet.surf);
        }
        if let Some(sky) = self.skies.iter_mut().find(|s| s.surf.is(wl)) {
            return Some(&mut sky.surf);
        }
        if let Some(prop) = self.props.iter_mut().find(|p| p.surf.is(wl)) {
            return Some(&mut prop.surf);
        }
        self.bars.iter_mut().find(|b| b.surf.is(wl)).map(|b| &mut b.surf)
    }

    fn new_surf(&mut self, wl: wl_surface::WlSurface) -> Surf {
        self.next_id += 1;
        let viewport = self.viewporter.as_ref().map(|v| v.get_viewport(&wl, &self.qh, Silent));
        let fractional = match (&self.fractional, &viewport) {
            (Some(manager), Some(_)) => Some(manager.get_fractional_scale(&wl, &self.qh, ScaleData(wl.clone()))),
            _ => None,
        };
        Surf {
            id: self.next_id,
            wl: Some(wl),
            viewport,
            _fractional: fractional,
            scale120: 0,
            int_scale: 1,
            w: 0.0,
            h: 0.0,
            configured: false,
            dirty: true,
            frame_pending: false,
            wants_frames: false,
            anim: Animator::new(),
            pieces: Vec::new(),
            hovered: None,
            pressed: None,
            pointer: None,
            target: None,
            focus: None,
            visible: None,
            last: None,
            buffers: Vec::new(),
            own_pool: None,
            shm: Some(self.shm.wl_shm().clone()),
        }
    }

    fn wanted(&self, name: &str) -> bool {
        self.config.outputs.is_empty() || self.config.outputs.iter().any(|o| o == name)
    }

    fn place_layer(&self, layer: &LayerSurface) {
        let t = &self.theme;
        let edge = if t.on_top { Anchor::TOP } else { Anchor::BOTTOM };
        layer.set_anchor(edge | Anchor::LEFT | Anchor::RIGHT);
        layer.set_size(0, t.surface_height() as u32);
        layer.set_exclusive_zone(self.bar_zone() as i32);
        layer.set_keyboard_interactivity(KeyboardInteractivity::None);
    }

    fn add_bar(&mut self, output: wl_output::WlOutput) {
        let Some(info) = self.outputs.info(&output) else { return };
        let name = info.name.clone().unwrap_or_default();
        if !self.wanted(&name) || self.bars.iter().any(|b| b.output == output) {
            return;
        }
        let wl = self.compositor.create_surface(&self.qh);
        let mut surf = self.new_surf(wl.clone());
        surf.int_scale = info.scale_factor;
        let layer = self.layer_shell.create_layer_surface(&self.qh, wl, Layer::Top, Some("asterism-bar"), Some(&output));
        self.place_layer(&layer);
        layer.commit();
        log::info!("bar on {name}");
        let output_height = info.logical_size.map_or(1080.0, |(_, h)| h as f32);
        let output_width = info.logical_size.map_or(0.0, |(w, _)| w as f32);
        let revealed = !self.bar_hides();
        self.bars.push(BarSurface { surf, layer, output, output_name: name, output_height, output_width, placed: Default::default(), out: false, inside: false, hide_gen: 0, revealed });
    }

    fn set_input_region(&self, bar: &BarSurface) {
        // Only the bar's own strip takes the pointer: the halos' room below lets clicks through.
        // Out of sight, only a thin strip along the screen's edge, to bring it out.
        let t = &self.theme;
        if let Ok(region) = Region::new(&self.compositor) {
            if bar.revealed {
                let top = if t.on_top { 0 } else { t.glow_room as i32 };
                region.add(0, top, bar.surf.w as i32, t.reserve() as i32);
            } else {
                let top = if t.on_top { 0 } else { bar.surf.h as i32 - 2 };
                region.add(0, top, bar.surf.w as i32, 2);
            }
            if let Some(wl) = &bar.surf.wl {
                wl.set_input_region(Some(region.wl_region()));
            }
        }
    }

    pub fn update(&mut self, update: Update) {
        match update {
            Update::Toast(id) => return self.toast(id),
            Update::Request(request) => return self.request(request),
            Update::WallpaperPalette(image, palette) => return self.wallpaper_palette(image, palette),
            Update::Notify(note) => return self.send(Command::Notify(note)),
            Update::LockNow => return self.start_lock(),
            Update::Lid { closed, docked } => return self.lid(closed, docked),
            Update::WifiJoined(ssid, ok, why) => return self.wifi_joined(ssid, ok, why),
            Update::Pairing(pairing) => return self.pairing(pairing),
            Update::FolderChosen(dir) => return self.wallpaper_folder_chosen(dir),
            Update::Day(day) => return self.day_read(day),
            Update::DaySaved(sent, written) => return self.day_saved(&sent, written),
            Update::Spectrum(levels) => {
                // Thirty a second: only the desktop shows them, the bar needn't hear of it
                self.model.spectrum = levels;
                for desk in &mut self.desks {
                    desk.dirty = true;
                }
                if let Some(index) = self.panel_index(PanelKind::Song) {
                    self.panels[index].surf.dirty = true;
                }
                return;
            }
            _ => {}
        }
        self.notice(&update);
        let notifications = matches!(update, Update::Notifications(_));
        let auth = matches!(update, Update::Auth(_));
        let icons = matches!(update, Update::AppIcon(..));
        let dock = matches!(update, Update::Compositor(_) | Update::AppIcon(..) | Update::Trash(_) | Update::Apps(_));
        let thumbnails = matches!(update, Update::Thumbnail(..));
        let media = matches!(update, Update::Media(_));
        // With the picker closed, a thumbnail is the photo frame's: only the newest is kept
        if let Update::Thumbnail(path, _) = &update
            && self.picker.is_none()
        {
            let path = path.clone();
            self.model.thumbnails.retain(|p, _| *p == path);
            self.requested.retain(|key| !key.starts_with("thumb:") || key.strip_prefix("thumb:").is_some_and(|k| std::path::Path::new(k) == path));
        }
        // What the desktop's widgets show: other news leaves them be
        let widgets = match &update {
            Update::Machine(_) => self.config.widgets.show.iter().any(|k| k == "system"),
            Update::Media(_) | Update::Weather(_) | Update::Art(..) | Update::Lyrics(..) | Update::Photos(..) | Update::Thumbnail(..) => true,
            _ => false,
        };
        self.model.apply(update);
        if media {
            self.notice_song();
            self.watch_spectrum();
        }
        if let Some(index) = self.panel_index(PanelKind::Song) {
            self.panels[index].surf.dirty = true;
        }
        if notifications {
            self.sync_toasts();
        }
        // The launcher finds open windows: they come and go while it shows
        if dock && let Some(index) = self.panel_index(PanelKind::Launcher) {
            self.launcher.set_windows(crate::launcher::open_windows(&self.model));
            self.panels[index].surf.dirty = true;
        }
        if auth {
            self.sync_auth();
        }
        for bar in &mut self.bars {
            bar.surf.dirty = true;
        }
        if let Some(popup) = self.popup.as_mut() {
            popup.surf.dirty = true;
        }
        if let Some(peek) = self.peek.as_mut() {
            peek.surf.dirty = true;
        }
        if icons && let Some(index) = self.panel_index(PanelKind::Launcher) {
            self.panels[index].surf.dirty = true;
        }
        if thumbnails && let Some(index) = self.panel_index(PanelKind::Wallpapers) {
            self.panels[index].surf.dirty = true;
        }
        if let Some(index) = self.panel_index(PanelKind::Control) {
            self.panels[index].surf.dirty = true;
        }
        self.redraw_day();
        if dock {
            self.redraw_dock();
        }
        if let Some(index) = self.panel_index(PanelKind::Dashboard) {
            self.panels[index].surf.dirty = true;
        }
        if widgets {
            for desk in &mut self.desks {
                desk.dirty = true;
            }
        }
    }

    fn send(&self, command: Command) {
        let _ = self.commands.send(command);
    }

    /// The shell's own windows (Settings) wear its mark, drawn in the theme's colours: kept
    /// with the other apps' icons, and drawn again whenever the colours change.
    fn own_icons(&mut self) {
        let icon = crate::logo::icon(&self.theme, 128);
        self.model.app_icons.insert(crate::logo::SETTINGS_APP.to_string(), icon);
        if let Some(index) = self.panel_index(PanelKind::Dock) {
            self.panels[index].surf.dirty = true;
        }
    }

    /// Whether the light scheme is wanted now: `[colors] mode`, and for "auto" the weather's sun.
    pub(super) fn light_wanted(&self) -> bool {
        let w = &self.model.weather;
        crate::theme::light_now(&self.config.colors, (&w.sunrise, &w.sunset))
    }

    /// "auto" turns light at sunrise and dark at sunset: everything is painted again then, and
    /// apps that follow the desktop's preference are told.
    fn follow_light(&mut self) {
        let light = self.light_wanted();
        if light != self.theme.light {
            log::info!("the {} scheme from now", if light { "light" } else { "dark" });
            self.theme = Theme::with_scheme(&self.config, self.theme.palette, light);
            self.repaint_everything();
            self.send_app_colors();
            self.sync_backdrops();
        }
        self.tell_colour_scheme();
    }

    /// GTK 4, libadwaita, browsers and the portal read the desktop's colour-scheme preference:
    /// set to the scheme shown, but only once you've chosen light or auto (a dark shell leaves
    /// your own choice alone), and only when it changes.
    fn tell_colour_scheme(&mut self) {
        let mode = self.config.colors.mode.trim().to_lowercase();
        if (mode == "light" || mode == "auto" || self.told_scheme.is_some()) && self.told_scheme != Some(self.theme.light) {
            self.told_scheme = Some(self.theme.light);
            let word = if self.theme.light { "prefer-light" } else { "prefer-dark" };
            self.send(Command::Run(format!("gsettings set org.gnome.desktop.interface color-scheme {word}")));
        }
    }

    /// The scheme's files for the apps that want them (written only where they changed).
    fn send_app_colors(&self) {
        if !self.config.colors.apps.is_empty() {
            self.send(Command::AppColors(Box::new(self.theme.palette), self.config.colors.apps.clone()));
        }
    }

    fn send_settings(&self) {
        self.send(Command::WeatherSettings(self.config.weather.clone()));
        self.send(Command::LockBeforeSleep(self.config.lock.before_sleep));
        self.send(Command::WatchPhones(self.config.phone.enabled));
        self.send(Command::Scripts(crate::scripts::placed(&self.config)));
        self.send_notification_rules();
    }

    fn send_notification_rules(&self) {
        let rules = self.config.notifications.apps.iter().map(|(app, rule)| (app.to_lowercase(), *rule)).collect();
        self.send(Command::NotificationRules(rules));
    }

    /// Once a second: the clock, a playing track's progress, and the config file.
    fn tick(&mut self) {
        self.expire_toasts();
        self.rotate_wallpaper();
        self.tick_live();
        self.tick_timers();
        self.save_day(false);
        self.apply_night_light();
        self.follow_light();
        self.watch_idle();
        self.sync_power_keys();
        if self.model.recording.is_some() {
            for bar in &mut self.bars {
                bar.surf.dirty = true;
            }
        }
        // The desktop's clock, and the song's progress and words, move on
        let playing = self.model.media.player().is_some_and(|p| p.playing);
        for desk in &mut self.desks {
            if playing || desk.parts.is_empty() {
                desk.dirty = true;
            }
        }
        self.watch_clipboard();
        self.watch_spectrum();
        self.sync_sky();
        // The pet, when it's wanted and not up yet (or its idle watch couldn't be made before
        // the seat was known)
        if self.config.dock.enabled && self.panel_index(PanelKind::Dock).is_none() {
            self.sync_dock();
        }
        // The bar's day button counts the tasks left: read them once at the start (the panel
        // reads them again each time it opens)
        if !self.model.day.loaded && !self.day_asked && self.config.layout.left.iter().chain(&self.config.layout.center).chain(&self.config.layout.right).any(|m| m == "day") {
            self.day_asked = true;
            self.send(Command::DayLoad(self.day_folder()));
        }
        let wanted = self.pets_wanted();
        if wanted > 0 && (self.pets.len() < wanted || self.pet_idle_watch.is_none()) {
            self.sync_pet();
        }
        let now = chrono::Local::now();
        let minute = now.format(if self.config.clock.seconds { "%H:%M:%S" } else { "%H:%M" }).to_string();
        if minute != self.last_minute {
            self.last_minute = minute;
            for bar in &mut self.bars {
                bar.surf.dirty = true;
            }
            for desk in &mut self.desks {
                desk.dirty = true;
            }
            if let Some(index) = self.panel_index(PanelKind::Control) {
                self.panels[index].surf.dirty = true;
            }
        }
        if let Some(popup) = self.popup.as_mut()
            && (popup.kind == Kind::Media && self.model.media.player().is_some_and(|p| p.playing) || popup.kind == Kind::Calendar)
        {
            popup.surf.dirty = true;
        }
        if now.timestamp() % 2 == 0 {
            let fresh = stamp(&self.config_path);
            if fresh != self.config_stamp {
                self.config_stamp = fresh;
                self.reload();
            }
        }
    }

    fn reload(&mut self) {
        log::info!("config changed, reading it again");
        // A file with a mistake in it (often one being edited) keeps the settings as they were,
        // rather than turning everything back to the defaults until it's fixed
        self.config = match Config::try_load(&self.config_path) {
            Ok(config) => config,
            Err(error) => {
                log::error!("{error}");
                self.send(Command::Notify(crate::model::Note { summary: crate::i18n::tr("The config has a mistake in it").into(), body: crate::i18n::trf("Keeping the settings as they were. {}", &[&error]), icon: "dialog-warning".into(), tag: "config", ..Default::default() }));
                return;
            }
        };
        crate::i18n::set(crate::i18n::choose(&self.config.language));
        self.send_settings();
        let palette = self.palette_now();
        self.theme = Theme::with_scheme(&self.config, palette, self.light_wanted());
        self.tools = tools_for(&self.config, self.idle_inhibit.is_some());
        // The same fonts, scanned once: only the family and the icons may change
        self.painter.configure(&self.config.font, &self.config.icons);
        let outputs: Vec<_> = self.outputs.outputs().collect();
        // Bars on outputs no longer wanted go, new ones come
        let keep: Vec<bool> = self.bars.iter().map(|b| self.wanted(&b.output_name)).collect();
        let mut index = 0;
        self.bars.retain(|_| {
            index += 1;
            keep[index - 1]
        });
        for output in outputs {
            self.add_bar(output);
        }
        self.keep_awake_somewhere();
        self.sync_backdrops();
        self.sync_desks();
        self.sync_edges();
        self.sync_sky();
        for bar in &self.bars {
            self.place_layer(&bar.layer);
            self.set_input_region(bar);
            bar.layer.commit();
        }
        // Colours and glow live in the theme, not in the pieces: paint everything again
        for bar in &mut self.bars {
            bar.surf.dirty = true;
            bar.surf.last = None;
        }
        self.close_menu();
        self.own_icons();
        // The picker shows some settings along its foot (and may be what changed them); a new
        // folder brings its own pictures
        if let Some(index) = self.panel_index(PanelKind::Wallpapers) {
            let folder = crate::wallpapers::directory(&self.config.wallpaper);
            if let Some(picker) = self.picker.as_mut()
                && picker.folder != folder
            {
                let (kept, screens) = (picker.kept(), std::mem::take(&mut picker.screens));
                *picker = crate::wallpapers::Picker::new(&self.config.wallpaper);
                picker.screens = screens;
                picker.restore(kept);
                self.model.thumbnails.clear();
                self.requested.retain(|key| !key.starts_with("thumb:"));
            }
            self.panels[index].surf.dirty = true;
        }
        self.send_app_colors();
        self.sync_pet();
        self.sync_dock();
    }


    /// Staying awake: an idle inhibitor on a bar, which is always on screen. The compositor
    /// then holds off idling whatever tool watches for it.
    fn toggle_awake(&mut self) {
        if let Some((inhibitor, _)) = self.inhibitor.take() {
            inhibitor.destroy();
            self.model.awake = false;
        } else {
            self.model.awake = true;
            self.keep_awake_somewhere();
        }
        for bar in &mut self.bars {
            bar.surf.dirty = true;
        }
    }

    /// Puts the inhibitor back on a bar that's still there, if staying awake.
    fn keep_awake_somewhere(&mut self) {
        if !self.model.awake {
            return;
        }
        if let Some((_, id)) = &self.inhibitor
            && self.bars.iter().any(|b| b.surf.id == *id)
        {
            return;
        }
        if let Some((old, _)) = self.inhibitor.take() {
            old.destroy();
        }
        let Some(manager) = &self.idle_inhibit else { return };
        if let Some(bar) = self.bars.first()
            && let Some(wl) = &bar.surf.wl
        {
            self.inhibitor = Some((manager.create_inhibitor(wl, &self.qh, Silent), bar.surf.id));
        }
    }

    // ---------------------------------------------------------------- keyboard

    /// A key pressed while a menu is open.
    fn key(&mut self, code: u32) {
        let Some(popup) = self.popup.as_mut() else { return };
        let in_submenu = !popup.state.tray_path.is_empty();
        match code {
            key::ESC | key::BACKSPACE if in_submenu => {
                popup.state.tray_path.pop();
                popup.surf.focus = None;
                popup.surf.dirty = true;
            }
            key::ESC => self.close_menu(),
            key::UP => self.move_focus(-1),
            key::DOWN => self.move_focus(1),
            key::TAB => self.move_focus(if self.shift { -1 } else { 1 }),
            key::HOME => self.move_focus(i32::MIN),
            key::END => self.move_focus(i32::MAX),
            key::PAGE_UP | key::PAGE_DOWN => {
                let page = popup.view_h * 0.8 * if code == key::PAGE_UP { -1.0 } else { 1.0 };
                if popup.max_scroll() > 0.0 {
                    popup.scroll_to(popup.scroll + page);
                } else {
                    self.move_focus(if code == key::PAGE_UP { i32::MIN } else { i32::MAX });
                }
            }
            key::LEFT | key::RIGHT => {
                let forward = code == key::RIGHT;
                let focused = popup.surf.focus.as_ref().and_then(|k| popup.focusables.iter().find(|f| &f.key == k));
                if let Some((slider, max)) = focused.and_then(|f| f.drag) {
                    self.nudge(slider, max, forward);
                } else if popup.kind == Kind::Calendar {
                    let month = popup.state.month + if forward { 1 } else { -1 };
                    self.act(Action::Month(month), None, 0);
                } else if let Some(Action::Submenu(path)) = focused.and_then(|f| f.left.clone()).filter(|_| forward) {
                    self.act(Action::Submenu(path), None, 0);
                    if let Some(popup) = self.popup.as_mut() {
                        popup.surf.focus = None;
                    }
                } else if !forward && in_submenu {
                    popup.state.tray_path.pop();
                    popup.surf.focus = None;
                    popup.surf.dirty = true;
                }
            }
            key::ENTER | key::KP_ENTER | key::SPACE => {
                let focused = popup.surf.focus.as_ref().and_then(|k| popup.focusables.iter().find(|f| &f.key == k));
                match focused.and_then(|f| f.left.clone()) {
                    Some(action) => {
                        let submenu = matches!(action, Action::Submenu(_));
                        self.act(action, None, 0);
                        if submenu && let Some(popup) = self.popup.as_mut() {
                            popup.surf.focus = None;
                        }
                    }
                    None if focused.is_none() => self.move_focus(1),
                    None => {}
                }
            }
            _ => {}
        }
    }

    /// Moves the keyboard to the next reachable piece (`i32::MIN` and `MAX` for the ends) and
    /// scrolls it into view.
    fn move_focus(&mut self, step: i32) {
        let Some(popup) = self.popup.as_mut() else { return };
        let count = popup.focusables.len() as i64;
        if count == 0 {
            return;
        }
        let current = popup.surf.focus.as_ref().and_then(|k| popup.focusables.iter().position(|f| &f.key == k));
        let next = match (current, step) {
            (_, i32::MIN) => 0,
            (_, i32::MAX) => count - 1,
            (None, s) if s < 0 => count - 1,
            (None, _) => 0,
            (Some(i), s) => (i as i64 + s as i64).clamp(0, count - 1),
        } as usize;
        let (y, h) = (popup.focusables[next].y, popup.focusables[next].h);
        popup.surf.focus = Some(popup.focusables[next].key.clone());
        popup.surf.dirty = true;
        popup.reveal(y, h);
    }

    /// Left and right on a slider: a twentieth of its range, five seconds for a track.
    fn nudge(&mut self, slider: Slider, max: f32, forward: bool) {
        let sign = if forward { 1.0 } else { -1.0 };
        let command = match slider {
            Slider::Volume => Some(Command::SetVolume((self.model.audio.volume + 0.05 * sign).clamp(0.0, max))),
            Slider::Brightness => Some(Command::SetBrightness((self.model.brightness.value + 0.05 * sign).clamp(0.01, max))),
            Slider::Stream(index) => self
                .model
                .audio
                .streams
                .iter()
                .find(|s| s.index == index)
                .map(|s| Command::SetStreamVolume(index, (s.volume + 0.05 * sign).clamp(0.0, max))),
            Slider::Seek => self
                .model
                .media
                .player()
                .map(|p| Command::MediaSeek(p.bus.clone(), (p.position_now() as f32 + 5_000_000.0 * sign).clamp(0.0, max) as i64)),
        };
        if let Some(command) = command {
            self.send(command);
        }
    }

    fn slide(&mut self, x: f32, done: bool) {
        let Some((on, drag)) = self.drag.as_mut() else { return };
        let fraction = ((x - drag.left) / drag.width).clamp(0.0, 1.0);
        drag.value = fraction * drag.max;
        let (on, key, value, slider) = (*on, drag.key.clone(), drag.value, drag.slider);
        let now = done || drag.sent.elapsed() >= Duration::from_millis(45);
        if now {
            drag.sent = Instant::now();
        }
        // The star follows the pointer right away, whatever the system says back
        let shown = (!done).then_some((key, value));
        match on {
            DragOn::Popup => {
                if let Some(popup) = self.popup.as_mut() {
                    popup.state.dragging = shown;
                    popup.surf.dirty = true;
                }
            }
            DragOn::Control => {
                self.control_state.dragging = shown;
                if let Some(index) = self.panel_index(PanelKind::Control) {
                    self.panels[index].surf.dirty = true;
                }
            }
        }
        if done {
            self.drag = None;
        }
        if !now {
            return;
        }
        let command = match slider {
            Slider::Volume => Some(Command::SetVolume(value)),
            Slider::Brightness => Some(Command::SetBrightness(value.max(0.01))),
            Slider::Stream(index) => Some(Command::SetStreamVolume(index, value)),
            Slider::Seek => self.model.media.player().map(|p| Command::MediaSeek(p.bus.clone(), value as i64)),
        };
        if let Some(command) = command {
            self.send(command);
        }
    }

    // ---------------------------------------------------------------- drawing

    pub fn flush(&mut self) {
        // A menu opened or closed, arranging began or ended: the bar out or in for it
        self.sync_bar_reveal();
        let now = Instant::now();
        let elapsed = now.duration_since(self.marquee_at).as_secs_f32();
        self.marquee_at = now;
        // The title slides on with time, once for every bar showing it
        if self.bars.iter().any(|b| b.surf.pieces.iter().any(|p| p.moving)) {
            let offset = self.marquee.entry("media".into()).or_insert(0.0);
            *offset += elapsed.min(0.1) * MARQUEE_SPEED;
        }
        let mut marquee_moving = false;
        for i in 0..self.bars.len() {
            if self.bars[i].surf.dirty && self.bars[i].surf.configured && !self.bars[i].surf.frame_pending {
                self.draw_bar(i);
            }
            marquee_moving |= self.bars[i].surf.pieces.iter().any(|p| p.moving);
        }
        if self.popup.as_ref().is_some_and(|p| p.surf.dirty && p.surf.configured && !p.surf.frame_pending) {
            self.draw_popup();
        }
        self.draw_peek();
        self.step_changes();
        self.step_live();
        self.release_backdrops();
        self.paint_backdrops();
        self.paint_edges();
        for index in 0..self.desks.len() {
            if self.desk_due(index) {
                self.draw_desk(index);
            }
        }
        for index in 0..self.panels.len() {
            let surf = &self.panels[index].surf;
            if surf.dirty && surf.configured && !surf.frame_pending {
                self.draw_panel(index);
            }
        }
        self.step_fades();
        // Text sliding by doesn't need every frame: thirty a second is smooth at its pace
        if marquee_moving && !self.marquee_timer {
            self.marquee_timer = true;
            let _ = self.handle.insert_source(Timer::from_duration(Duration::from_millis(33)), |_, _, app| {
                app.marquee_timer = false;
                for bar in &mut app.bars {
                    if bar.surf.pieces.iter().any(|p| p.moving) {
                        bar.surf.dirty = true;
                    }
                }
                TimeoutAction::Drop
            });
        }
    }

    fn draw_bar(&mut self, index: usize) {
        let App { bars, painter, theme, model, config, tools, marquee, pool, qh, bar_arrange, bar_carry, backdrops, .. } = self;
        let bar = &mut bars[index];
        // A bare bar takes dark ink where the wallpaper under it is light
        let ground = backdrops.iter().find(|b| b.output == bar.output).and_then(|b| b.under_bar.as_ref());
        let start = Instant::now();
        let width = if bar.output_width > 0.0 { bar.output_width } else { bar.surf.w };
        // The carried item shows only on the bar it's carried on
        let arrange = bar::Arranging { mode: bar_arrange.mode, carry: bar_carry.as_ref().filter(|c| c.bar == index).map(|c| c.carry.clone()) };
        let damage = render_bar(&mut bar.surf, painter, theme, model, config, tools, marquee, &bar.output_name, width, Some(&arrange), &mut bar.placed, ground, bar.revealed);
        let drawn = start.elapsed();
        if let Some(damage) = damage {
            present(&mut bar.surf, damage, pool, qh);
        }
        log::trace!("bar frame: drawn in {drawn:?}, sent in {:?}, damage {damage:?}", start.elapsed() - drawn);
    }

    fn draw_popup(&mut self) {
        let Some(mut popup) = self.popup.take() else { return };
        popup.surf.dirty = false;
        popup.surf.anim.begin();
        let mut anim = std::mem::replace(&mut popup.surf.anim, Animator::new());
        let mut built = self.build_menu_with(&popup.kind, &mut popup.state, &mut anim);
        popup.surf.anim = anim;
        popup.content_h = built.fit(self.menu_room(popup.parent));
        popup.view_h = built.h;
        popup.scroll = popup.scroll.clamp(0.0, popup.max_scroll());
        popup.focusables = built
            .pieces
            .iter()
            .filter(|p| p.key != "card" && (p.actions.left.is_some() || p.actions.drag.is_some()))
            .map(|p| Focusable { key: p.key.clone(), y: p.y, h: p.h, left: p.actions.left.clone(), drag: p.actions.drag })
            .collect();
        if let Some(focus) = popup.surf.focus.clone()
            && !popup.focusables.iter().any(|f| f.key == focus)
        {
            popup.surf.focus = None;
        }
        let scroll = (popup.max_scroll() > 0.0).then_some(Scroll { offset: popup.scroll, content: popup.content_h, view: popup.view_h });
        let (w, h) = (built.w + POPUP_MARGIN * 2.0, built.h + POPUP_MARGIN * 2.0);
        // The content grew or shrank: the menu follows
        if (h - popup.surf.h).abs() > 0.5 || (w - popup.surf.w).abs() > 0.5 {
            if let Some(positioner) = self.positioner(built.w, built.h, popup.anchor) {
                let m = POPUP_MARGIN as i32;
                popup.popup.xdg_surface().set_window_geometry(m, m, built.w.ceil() as i32, built.h.ceil() as i32);
                popup.popup.reposition(&positioner, 1);
            }
            popup.surf.w = w;
            popup.surf.h = h;
        }
        // The notification centre over a blur: its card frosted glass
        let frosted = matches!(popup.kind, Kind::Notifications) && self.blurs(self.config.blur.notifications);
        let wanted = if frosted { blur::card_rows(&built.pieces, POPUP_MARGIN, POPUP_MARGIN) } else { Vec::new() };
        let blur_changed = match popup.surf.wl.clone() {
            Some(wl) => popup.blur.set(&wl, wanted, self.blur_effects.as_ref(), &self.compositor, &self.qh),
            None => false,
        };
        let frosted_theme = frosted.then(|| self.theme.frosted());
        let theme = frosted_theme.as_ref().unwrap_or(&self.theme);
        match render_popup(&mut popup.surf, built.pieces, &mut self.painter, theme, scroll) {
            Some(damage) => present(&mut popup.surf, damage, &mut self.pool, &self.qh),
            None => {
                if blur_changed && let Some(wl) = &popup.surf.wl {
                    wl.commit();
                }
            }
        }
        self.popup = Some(popup);
    }

    // ---------------------------------------------------------------- pointer

    fn set_cursor(&mut self, shape: Shape) {
        if self.cursor_shape == Some(shape) {
            return;
        }
        self.cursor_shape = Some(shape);
        if let Some(device) = &self.cursor {
            device.set_shape(self.enter_serial, shape);
        }
    }

    /// Which of the shell's surfaces this is.
    fn which(&self, wl: &wl_surface::WlSurface) -> Option<Which> {
        if self.popup.as_ref().is_some_and(|p| p.surf.is(wl)) {
            return Some(Which::Popup);
        }
        if let Some(i) = self.panels.iter().position(|p| p.surf.is(wl)) {
            return Some(Which::Panel(i));
        }
        self.bars.iter().position(|b| b.surf.is(wl)).map(Which::Bar)
    }

    fn surf_of(&mut self, which: Which) -> Option<&mut Surf> {
        match which {
            Which::Popup => self.popup.as_mut().map(|p| &mut p.surf),
            Which::Panel(i) => self.panels.get_mut(i).map(|p| &mut p.surf),
            Which::Bar(i) => self.bars.get_mut(i).map(|b| &mut b.surf),
        }
    }

}

/// One of the shell's surfaces.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Which {
    Bar(usize),
    Popup,
    Panel(usize),
}

pub fn run(config_path: PathBuf) -> anyhow::Result<()> {
    let config = Config::load(&config_path);
    crate::i18n::set(crate::i18n::choose(&config.language));
    let grown_from = crate::palette::picture_of(&config);
    let theme = Theme::new(&config);
    let conn = Connection::connect_to_env().map_err(|e| anyhow::anyhow!("can't reach the Wayland compositor: {e}"))?;
    let (globals, queue) = registry_queue_init::<App>(&conn)?;
    let qh = queue.handle();
    let mut event_loop: EventLoop<'static, App> = EventLoop::try_new()?;
    let handle = event_loop.handle();
    WaylandSource::new(conn.clone(), queue).insert(handle.clone()).map_err(|e| anyhow::anyhow!("{e}"))?;

    let compositor = CompositorState::bind(&globals, &qh)?;
    let layer_shell = LayerShell::bind(&globals, &qh).map_err(|_| anyhow::anyhow!("this compositor has no layer shell (wlr-layer-shell)"))?;
    let xdg = XdgShell::bind(&globals, &qh)?;
    let shm = Shm::bind(&globals, &qh)?;
    let pool = SlotPool::new(1920 * 80 * 4, &shm)?;
    let cursor_shapes = CursorShapeManager::bind(&globals, &qh).ok();
    let fractional = globals.bind::<WpFractionalScaleManagerV1, App, Silent>(&qh, 1..=1, Silent).ok();
    let viewporter = globals.bind::<WpViewporter, App, Silent>(&qh, 1..=1, Silent).ok();
    let idle_inhibit = globals.bind::<ZwpIdleInhibitManagerV1, App, Silent>(&qh, 1..=1, Silent).ok();
    if idle_inhibit.is_none() {
        log::info!("no idle-inhibit protocol here: staying awake goes through systemd-inhibit");
    }

    let (clip_sender, clip_reads) = calloop::channel::channel::<clipboard::ClipRead>();
    handle
        .insert_source(clip_reads, |event, _, app: &mut App| {
            if let calloop::channel::Event::Msg(read) = event {
                app.clipboard_read(read);
            }
        })
        .map_err(|e| anyhow::anyhow!("{e}"))?;
    let (painted, finished) = calloop::channel::channel::<Painted>();
    handle
        .insert_source(finished, |event, _, app: &mut App| {
            if let calloop::channel::Event::Msg(picture) = event {
                app.painted(picture);
            }
        })
        .map_err(|e| anyhow::anyhow!("{e}"))?;
    let (live_frames, frames) = calloop::channel::channel::<crate::live::Frame>();
    handle
        .insert_source(frames, |event, _, app: &mut App| {
            if let calloop::channel::Event::Msg(frame) = event {
                app.live_frame(frame);
            }
        })
        .map_err(|e| anyhow::anyhow!("{e}"))?;
    let (sender, receiver) = calloop::channel::channel();
    let roles = crate::services::Roles { notification_daemon: config.notifications.daemon, control_socket: true, polkit_agent: config.polkit_agent, lock: true, bluetooth_agent: true };
    let commands = crate::services::spawn(sender, crate::services::detect_compositor(), roles);
    handle
        .insert_source(receiver, |event, _, app: &mut App| {
            if let calloop::channel::Event::Msg(update) = event {
                app.update(update);
            }
        })
        .map_err(|e| anyhow::anyhow!("{e}"))?;
    handle
        .insert_source(Timer::immediate(), |_, _, app: &mut App| {
            app.tick();
            let millis = 1000 - chrono::Local::now().timestamp_subsec_millis().min(999) as u64;
            TimeoutAction::ToDuration(Duration::from_millis(millis + 5))
        })
        .map_err(|e| anyhow::anyhow!("{e}"))?;

    let mut app = App {
        registry: RegistryState::new(&globals),
        seat_state: SeatState::new(&globals, &qh),
        outputs: OutputState::new(&globals, &qh),
        compositor,
        layer_shell,
        xdg,
        shm,
        pool,
        cursor_shapes,
        fractional,
        viewporter,
        qh: qh.clone(),
        handle: handle.clone(),
        seat: None,
        pointer: None,
        cursor: None,
        relative_manager: smithay_client_toolkit::seat::relative_pointer::RelativePointerState::bind(&globals, &qh),
        relative: None,
        cursor_shape: None,
        enter_serial: 0,
        scroll: 0.0,
        keyboard: None,
        shift: false,
        modifiers: Default::default(),
        panels: Vec::new(),
        toasts: Vec::new(),
        toasts_hovered: false,
        osd: None,
        osd_generation: 0,
        launcher: crate::launcher::Launcher::new(),
        picker: None,
        folder_asked: None,
        grown_from,
        told_scheme: None,
        sheet: None,
        dashboard: None,
        settings: None,
        wifi: None,
        pair: None,
        overview: None,
        desks: Vec::new(),
        widget_places: crate::widgets::load_places(),
        widget_fits: HashMap::new(),
        day_asked: false,
        widget_drag: None,
        desk_edit: false,
        spectrum_on: false,
        keyboard_on: None,
        desk_menu: None,
        photo_step: 0,
        last_track: None,
        song_generation: 0,
        started: Instant::now(),
        pets: Vec::new(),
        peek: None,
        peek_wait: None,
        dock: dock::DockState::default(),
        bt_warned: HashSet::new(),
        battery_watch: Default::default(),
        fading: Vec::new(),
        catcher: None,
        skies: Vec::new(),
        sky_timer: false,
        sky_held: false,
        sky_seen: None,
        sky_last: None,
        sky_over: false,
        sky_press: None,
        pet_timer: false,
        pet_idle: false,
        pet_idle_watch: None,
        pet_pointer: None,
        props: Vec::new(),
        props_stepped: Instant::now(),
        clip_manager: clipboard::bind_clipboard(&globals, &qh),
        clip_device: None,
        clip_source: None,
        clip_picker: None,
        clip_sender,
        idle_notifier: idle::bind_idle(&globals, &qh),
        blur_effects: blur::bind_blur(&globals, &qh),
        blur_capable: false,
        idle_watches: Vec::new(),
        dimmed: false,
        veils: Vec::new(),
        screens_off: false,
        power_keys: None,
        gamma_manager: night::bind_gamma(&globals, &qh),
        gammas: Vec::new(),
        gamma_refused: false,
        night_forced: None,
        night_scheduled: None,
        wallpaper_changed: Instant::now(),
        drag: None,
        bar_arrange: Default::default(),
        bar_carry: None,
        password: Default::default(),
        auth_cookie: None,
        control_state: popups::State::default(),
        day_state: popups::State::default(),
        day_dirty: None,
        day_base: Default::default(),
        day_saving: false,
        day_failed: false,
        inhibitor: None,
        bars: Vec::new(),
        backdrops: Vec::new(),
        edges: Vec::new(),
        painted,
        live_frames,
        next_player: 0,
        live_away: false,
        live_locked: false,
        live_held_since: None,
        live_idle_watch: None,
        popup: None,
        next_id: 0,
        config_stamp: stamp(&config_path),
        config_path,
        tools: tools_for(&config, idle_inhibit.is_some()),
        idle_inhibit,
        painter: Painter::new(&config.font, &config.icons),
        theme,
        config,
        model: Model::default(),
        commands,
        requested: HashSet::new(),
        marquee: HashMap::new(),
        marquee_at: Instant::now(),
        marquee_timer: false,
        last_minute: String::new(),
        last_transition: None,
    };
    app.send_settings();
    app.send_app_colors();
    app.own_icons();

    loop {
        event_loop.dispatch(None, &mut app)?;
        app.flush();
        let _ = conn.flush();
    }
}
