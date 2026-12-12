//! The menus that open from the bar, each one a card of night sky: the calendar, the music,
//! the sound, the network, bluetooth, the battery, the session, the machine, the keyboard and
//! the tray apps' own menus.

use crate::bar::{rate, send};
use crate::config::Config;
use crate::i18n::{tr, trf};
use crate::model::{Battery, Command, MenuEntry, Model};
use crate::render::text::{Font, Text};
use crate::theme::{Rgba, Theme};
use crate::ui::{Action, Animator, Ease, Piece, Prim, Slider};
use chrono::{Datelike, Duration, NaiveDate};
use std::collections::HashSet;

mod control;
mod day;
mod desktop;
mod menus;
pub use control::*;
pub use day::*;
pub use desktop::*;
use menus::*;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Kind {
    Calendar,
    Media,
    Sound,
    Network,
    Bluetooth,
    Power,
    Session,
    Machine,
    Traffic,
    Keyboard,
    Notifications,
    Timer,
    Weather,
    Capture,
    Privacy,
    Phone,
    Tray(String),
}

impl Kind {
    fn width(&self) -> f32 {
        match self {
            Kind::Calendar => 300.0,
            Kind::Media | Kind::Sound | Kind::Privacy => 320.0,
            Kind::Session | Kind::Keyboard => 230.0,
            Kind::Traffic => 260.0,
            Kind::Tray(_) => 270.0,
            Kind::Notifications => 380.0,
            _ => 300.0,
        }
    }
}

/// What a menu remembers while it's open.
#[derive(Default)]
pub struct State {
    pub month: i32,
    pub tray_path: Vec<i32>,
    pub armed: Option<String>,
    /// A slider being dragged keeps the value under the pointer, not the one last reported.
    pub dragging: Option<(String, f32)>,
    /// The day panel: what's being typed into (1 a new task, 2 the notes, 0 nothing), and the
    /// new task so far.
    pub day_field: u8,
    pub day_typed: String,
    /// Where in the notes the next key goes (`crate::day::edit`).
    pub day_cursor: usize,
}

pub struct Ctx<'a> {
    pub model: &'a Model,
    pub config: &'a Config,
    pub theme: &'a Theme,
    pub text: &'a mut Text,
    pub anim: &'a mut Animator,
    pub state: &'a State,
    pub now: chrono::DateTime<chrono::Local>,
    /// Asked for once, like an album cover not fetched yet.
    pub requests: Vec<Command>,
    pub requested: &'a HashSet<String>,
}

pub struct Built {
    pub w: f32,
    pub h: f32,
    pub pieces: Vec<Piece>,
}

const PAD: f32 = 18.0;
/// Room between the control centre's last divider and its session buttons.
const SESSION_GAP: f32 = 8.0;
const ROW: f32 = 34.0;

/// How a row ends on the right.
#[derive(Clone, Copy, PartialEq)]
enum Mark {
    None,
    Switch(bool),
    Check(bool),
    Radio(bool),
}

struct Col<'c, 'a> {
    ctx: &'c mut Ctx<'a>,
    pieces: Vec<Piece>,
    y: f32,
    w: f32,
}

pub fn battery_line(b: &Battery) -> String {
    let level = (b.level * 100.0).round();
    let time = |seconds: i64| {
        let minutes = seconds / 60;
        if minutes >= 60 { format!("{}h {:02}min", minutes / 60, minutes % 60) } else { format!("{minutes} min") }
    };
    if b.full || (!b.on_battery && level >= 99.0) {
        trf("{}% · full", &[&level])
    } else if !b.on_battery {
        if b.time_to_full > 0 { trf("{}% · full in {}", &[&level, &time(b.time_to_full)]) } else { trf("{}% · charging", &[&level]) }
    } else if b.time_to_empty > 0 {
        trf("{}% · {} left", &[&level, &time(b.time_to_empty)])
    } else {
        format!("{level}%")
    }
}

fn clock_time(micros: i64) -> String {
    let total = (micros.max(0) / 1_000_000) as u64;
    let (minutes, seconds) = (total / 60, total % 60);
    if minutes >= 60 { format!("{}:{:02}:{seconds:02}", minutes / 60, minutes % 60) } else { format!("{minutes}:{seconds:02}") }
}

/// The moon's age in days, 0 at new moon, from a known new moon and the synodic month.
fn moon_age(date: NaiveDate) -> f64 {
    let known = NaiveDate::from_ymd_opt(2000, 1, 6).expect("date");
    let days = (date - known).num_days() as f64 + 0.5 - 0.76;
    days.rem_euclid(29.530_588_853)
}

fn moon_name(age: f64) -> &'static str {
    let k = age / 29.530_588_853;
    match (k * 8.0).round() as i32 % 8 {
        0 => "New moon",
        1 => "Waxing crescent",
        2 => "First quarter",
        3 => "Waxing gibbous",
        4 => "Full moon",
        5 => "Waning gibbous",
        6 => "Last quarter",
        _ => "Waning crescent",
    }
}

impl<'c, 'a> Col<'c, 'a> {
    fn theme(&self) -> &'a Theme {
        self.ctx.theme
    }

    fn push(&mut self, mut piece: Piece, h: f32) {
        piece.x = PAD;
        piece.y = self.y;
        self.y += h;
        self.pieces.push(piece);
    }

    fn gap(&mut self, h: f32) {
        self.y += h;
    }

    // The helpers below put their words through `tr`, so a literal passed to them is
    // translated where it's drawn; what isn't in the table (a device's name) stays as it is.
    fn title(&mut self, key: &str, title: &str, subtitle: &str) {
        let (title, subtitle) = (tr(title), tr(subtitle));
        let t = self.theme();
        let font = Font::new(t.text + 5.0).weight(500);
        let small = Font::new(t.text - 1.0);
        let (_, th) = self.ctx.text.measure(title, font);
        let (_, sh) = if subtitle.is_empty() { (0.0, 0.0) } else { self.ctx.text.measure(subtitle, small) };
        let mut piece = Piece::new(key, self.w, th + sh);
        piece.prims.push(Prim::Text { x: 0.0, y: 0.0, text: title.into(), font, color: t.color_text });
        if !subtitle.is_empty() {
            let shown = crate::bar::Ctx::ellipsize_with(self.ctx.text, subtitle, small, self.w);
            piece.prims.push(Prim::Text { x: 0.0, y: th - 2.0, text: shown, font: small, color: t.color_soft });
        }
        self.push(piece, th + sh + 8.0);
    }

    fn separator(&mut self) {
        let t = self.theme();
        let mut piece = Piece::new(format!("sep.{}", self.y), self.w, 9.0);
        piece.prims.push(Prim::Line { points: vec![(0.0, 4.5), (self.w, 4.5)], width: 1.0, color: t.outline_variant });
        self.push(piece, 9.0);
    }

    fn note(&mut self, text: &str) {
        let text = tr(text);
        let t = self.theme();
        let font = Font::new(t.text - 1.0);
        let (_, th) = self.ctx.text.measure(text, font);
        let shown = crate::bar::Ctx::ellipsize_with(self.ctx.text, text, font, self.w);
        let mut piece = Piece::new(format!("note.{}", self.y), self.w, th);
        piece.prims.push(Prim::Text { x: 0.0, y: 0.0, text: shown, font, color: t.color_soft });
        self.push(piece, th + 4.0);
    }

    /// What shows when there's nothing to show: an icon in a soft disc, a line saying so, and a
    /// quieter one saying what will turn up here (or what to do), centred.
    fn empty(&mut self, key: &str, icon: &str, headline: &str, hint: &str) {
        let (headline, hint) = (tr(headline), tr(hint));
        let t = self.theme();
        let strong = Font::new(t.text).weight(500);
        let small = Font::new(t.text - 1.0);
        let lines = self.ctx.text.wrap(hint, small, self.w - 24.0, 3);
        let (_, sh) = self.ctx.text.measure("Ag", strong);
        let (_, lh) = self.ctx.text.measure("Ag", small);
        let disc = 44.0;
        let h = 10.0 + disc + 12.0 + sh + 4.0 + lh * lines.len() as f32 + 8.0;
        let mut piece = Piece::new(key, self.w, h);
        let cx = self.w / 2.0;
        piece.prims.push(Prim::Rect { x: cx - disc / 2.0, y: 10.0, w: disc, h: disc, radius: disc / 2.0, color: t.container_high });
        piece.prims.push(Prim::Icon { x: cx - 11.0, y: 10.0 + (disc - 22.0) / 2.0, size: 22.0, name: icon.into(), color: t.color_soft });
        let mut y = 10.0 + disc + 12.0;
        let (hw, _) = self.ctx.text.measure(headline, strong);
        piece.prims.push(Prim::Text { x: ((self.w - hw) / 2.0).round(), y, text: headline.into(), font: strong, color: t.color_text });
        y += sh + 4.0;
        for line in lines {
            let (lw, _) = self.ctx.text.measure(&line, small);
            piece.prims.push(Prim::Text { x: ((self.w - lw) / 2.0).round(), y, text: line, font: small, color: t.color_soft });
            y += lh;
        }
        self.push(piece, h);
    }

    /// A row of pill buttons sharing the width; a filled one is the main thing to do.
    fn buttons(&mut self, key: &str, items: Vec<(String, bool, Option<Action>)>) {
        let t = self.theme();
        let (gap, h) = (8.0, 34.0);
        let n = items.len().max(1) as f32;
        let w = ((self.w - gap * (n - 1.0)) / n).floor();
        let font = Font::new(t.text - 1.0).weight(500);
        for (i, (label, filled, action)) in items.into_iter().enumerate() {
            let mut piece = Piece::new(format!("{key}.{i}"), w, h);
            if filled {
                piece.prims.push(Prim::Rect { x: 0.0, y: 0.0, w, h, radius: h / 2.0, color: t.primary });
            } else {
                outlined(&mut piece, t, w, h, h / 2.0, t.card_deep);
            }
            let shown = crate::bar::Ctx::ellipsize_with(self.ctx.text, tr(&label), font, w - 12.0);
            let (lw, lh) = self.ctx.text.measure(&shown, font);
            piece.prims.push(Prim::Text { x: ((w - lw) / 2.0).round(), y: ((h - lh) / 2.0).round(), text: shown, font, color: if filled { t.on_primary } else { t.color_text } });
            piece.highlight = true;
            piece.actions.left = action;
            piece.x = PAD + i as f32 * (w + gap);
            piece.y = self.y;
            self.pieces.push(piece);
        }
        self.y += h + 10.0;
    }

    /// A big time, with a word beside it, and a thin bar for how far along it is.
    fn big_time(&mut self, key: &str, time: &str, about: &str, progress: Option<f32>, color: Rgba) {
        let about = tr(about);
        let t = self.theme();
        let font = Font::new(t.text + 17.0).weight(500).tnum();
        let small = Font::new(t.text - 1.0);
        let (tw, th) = self.ctx.text.measure(time, font);
        let (_, sh) = self.ctx.text.measure("Ag", small);
        let mut piece = Piece::new(key, self.w, th);
        piece.prims.push(Prim::Text { x: 0.0, y: 0.0, text: time.into(), font, color: t.color_text });
        let about = crate::bar::Ctx::ellipsize_with(self.ctx.text, about, small, self.w - tw - 12.0);
        piece.prims.push(Prim::Text { x: tw + 10.0, y: th - sh - 6.0, text: about, font: small, color: t.color_soft });
        self.push(piece, th + 2.0);
        if let Some(progress) = progress {
            let mut bar = Piece::new(format!("{key}.bar"), self.w, 4.0);
            bar.prims.push(Prim::Rect { x: 0.0, y: 0.0, w: self.w, h: 4.0, radius: 2.0, color: t.outline_variant });
            bar.prims.push(Prim::Rect { x: 0.0, y: 0.0, w: (self.w * progress.clamp(0.0, 1.0)).max(4.0), h: 4.0, radius: 2.0, color });
            self.push(bar, 14.0);
        }
    }

    /// A small letter-spaced capital label over a group, in the accent.
    fn label(&mut self, text: &str) {
        let t = self.theme();
        let font = Font::new(t.text - 2.0).weight(600).spacing(1.0);
        let text = tr(text).to_uppercase();
        let (_, th) = self.ctx.text.measure(&text, font);
        let shown = crate::bar::Ctx::ellipsize_with(self.ctx.text, &text, font, self.w);
        let mut piece = Piece::new(format!("label.{}", self.y), self.w, th);
        piece.prims.push(Prim::Text { x: 0.0, y: 0.0, text: shown, font, color: t.primary });
        self.push(piece, th + 6.0);
    }

    #[allow(clippy::too_many_arguments)]
    fn row(&mut self, key: &str, icon: Option<&str>, label: &str, value: &str, mark: Mark, enabled: bool, action: Option<Action>) {
        let (label, value) = (tr(label), tr(value));
        let t = self.theme();
        let font = Font::new(t.text);
        let small = Font::new(t.text - 1.0).tnum();
        let mut piece = Piece::new(key, self.w, ROW);
        let dim = if enabled { 1.0 } else { 0.4 };
        let mut x = 6.0;
        if let Some(icon) = icon {
            piece.prims.push(Prim::Icon { x, y: (ROW - 18.0) / 2.0, size: 18.0, name: icon.into(), color: t.color_text.fade(dim) });
            x += 26.0;
        }
        let mark_w = match mark {
            Mark::None => 0.0,
            Mark::Switch(_) => 38.0,
            Mark::Check(_) | Mark::Radio(_) => 22.0,
        };
        let (vw, vh) = if value.is_empty() { (0.0, 0.0) } else { self.ctx.text.measure(value, small) };
        let right = self.w - 6.0 - mark_w - if vw > 0.0 { vw + 8.0 } else { 0.0 };
        let (_, lh) = self.ctx.text.measure("Ag", font);
        let shown = crate::bar::Ctx::ellipsize_with(self.ctx.text, label, font, (right - x).max(10.0));
        piece.prims.push(Prim::Text { x, y: (ROW - lh) / 2.0, text: shown, font, color: t.color_text.fade(dim) });
        if vw > 0.0 {
            piece.prims.push(Prim::Text { x: right + 8.0, y: (ROW - vh) / 2.0, text: value.into(), font: small, color: t.color_soft.fade(dim) });
        }
        let end = self.w - 6.0;
        match mark {
            Mark::Switch(on) => {
                // A compact switch: a quiet track with a soft thumb, the track in the accent when on
                let glide = self.ctx.anim.value(&format!("{key}.switch"), if on { 1.0 } else { 0.0 }, t.normal, Ease::Expressive);
                let (sw, sh) = (36.0, 20.0);
                let sx = end - sw;
                let sy = (ROW - sh) / 2.0;
                piece.prims.push(Prim::Rect { x: sx, y: sy, w: sw, h: sh, radius: sh / 2.0, color: t.outline_variant.mix(t.primary, glide.clamp(0.0, 1.0)) });
                let thumb = 14.0;
                let cx = sx + sh / 2.0 + (sw - sh) * glide;
                piece.prims.push(Prim::Rect { x: cx - thumb / 2.0, y: ROW / 2.0 - thumb / 2.0, w: thumb, h: thumb, radius: thumb / 2.0, color: t.color_soft.mix(t.on_primary, glide.clamp(0.0, 1.0)) });
            }
            Mark::Radio(on) => {
                // A ring, with a dot inside when chosen
                let (cx, cy) = (end - 10.0, ROW / 2.0);
                let ring = if on { t.primary } else { t.color_soft };
                piece.prims.push(Prim::Rect { x: cx - 10.0, y: cy - 10.0, w: 20.0, h: 20.0, radius: 10.0, color: ring });
                piece.prims.push(Prim::Rect { x: cx - 8.0, y: cy - 8.0, w: 16.0, h: 16.0, radius: 8.0, color: t.card_deep });
                if on {
                    piece.prims.push(Prim::Rect { x: cx - 5.0, y: cy - 5.0, w: 10.0, h: 10.0, radius: 5.0, color: t.primary });
                }
            }
            Mark::Check(on) => {
                if on {
                    piece.prims.push(Prim::Icon { x: end - 20.0, y: (ROW - 20.0) / 2.0, size: 20.0, name: "check".into(), color: t.primary });
                }
            }
            Mark::None => {}
        }
        if enabled && action.is_some() {
            piece.highlight = true;
            piece.actions.left = action;
        }
        self.push(piece, ROW);
    }

    /// A slider is a line with a star on it: the star is the value.
    fn slider(&mut self, key: &str, icon: Option<(&str, Option<Action>)>, value: f32, max: f32, slider: Slider, label: &str) {
        let t = self.theme();
        let value = match &self.ctx.state.dragging {
            Some((k, v)) if k == key => *v,
            _ => value,
        };
        let height = 30.0;
        let mut x0 = 4.0;
        if let Some((name, action)) = icon {
            let mut button = Piece::new(format!("{key}.icon"), 22.0, height);
            button.prims.push(Prim::Icon { x: 2.0, y: (height - 18.0) / 2.0, size: 18.0, name: name.into(), color: t.color_text });
            button.actions.left = action;
            button.lift = true;
            button.x = PAD;
            button.y = self.y;
            self.pieces.push(button);
            x0 = 30.0;
        }
        let font = Font::new(t.text - 1.0).tnum();
        let (lw, lh) = if label.is_empty() { (0.0, 0.0) } else { self.ctx.text.measure(label, font) };
        let label_room = if label.is_empty() { 0.0 } else { lw.max(34.0) + 10.0 };
        let mut piece = Piece::new(key, self.w - x0 - label_room, height);
        let track = piece.w - 14.0;
        let fraction = (value / max).clamp(0.0, 1.0);
        let cy = height / 2.0;
        // A thin track, filled in the accent up to a round thumb
        let at = 7.0 + track * fraction;
        let bar = 4.0;
        piece.prims.push(Prim::Rect { x: 7.0, y: cy - bar / 2.0, w: track, h: bar, radius: bar / 2.0, color: t.outline_variant });
        if at - 7.0 > 0.5 {
            piece.prims.push(Prim::Rect { x: 7.0, y: cy - bar / 2.0, w: at - 7.0, h: bar, radius: bar / 2.0, color: t.primary });
        }
        let thumb = 7.0;
        piece.prims.push(Prim::Rect { x: at - thumb, y: cy - thumb, w: thumb * 2.0, h: thumb * 2.0, radius: thumb, color: t.primary });
        piece.pad = 18.0;
        piece.actions.drag = Some((slider, max));
        piece.x = PAD + x0;
        piece.y = self.y;
        self.pieces.push(piece);
        if !label.is_empty() {
            let mut text = Piece::new(format!("{key}.label"), label_room, height);
            text.prims.push(Prim::Text { x: label_room - lw, y: (height - lh) / 2.0, text: label.into(), font, color: t.color_soft });
            text.x = PAD + self.w - label_room;
            text.y = self.y;
            self.pieces.push(text);
        }
        self.y += height + 2.0;
    }
}

impl crate::bar::Ctx<'_> {
    pub fn ellipsize_with(text: &mut Text, value: &str, font: Font, limit: f32) -> String {
        if text.measure(value, font).0 <= limit {
            return value.to_string();
        }
        let chars: Vec<char> = value.chars().collect();
        let (mut low, mut high) = (0, chars.len());
        while low < high {
            let mid = (low + high).div_ceil(2);
            let candidate: String = chars[..mid].iter().collect::<String>() + "…";
            if text.measure(&candidate, font).0 <= limit { low = mid } else { high = mid - 1 }
        }
        chars[..low].iter().collect::<String>().trim_end().to_string() + "…"
    }
}

pub fn build(kind: &Kind, ctx: &mut Ctx<'_>) -> Built {
    let w = kind.width();
    let col_theme = ctx.theme;
    let mut col = Col { ctx, pieces: Vec::new(), y: PAD, w: w - PAD * 2.0 };
    match kind {
        Kind::Calendar => calendar(&mut col),
        Kind::Media => media(&mut col),
        Kind::Sound => sound(&mut col),
        Kind::Network => network(&mut col),
        Kind::Bluetooth => bluetooth(&mut col),
        Kind::Power => power(&mut col),
        Kind::Session => session(&mut col),
        Kind::Machine => machine(&mut col),
        Kind::Traffic => traffic(&mut col),
        Kind::Keyboard => keyboard(&mut col),
        Kind::Notifications => notifications(&mut col),
        Kind::Timer => timer(&mut col),
        Kind::Weather => weather(&mut col),
        Kind::Capture => capture(&mut col),
        Kind::Privacy => privacy(&mut col),
        Kind::Phone => phone(&mut col),
        Kind::Tray(id) => tray(&mut col, id),
    }
    let h = (col.y - 4.0 + PAD).round();
    let mut pieces = Vec::with_capacity(col.pieces.len() + 1);
    pieces.push(card(col_theme, w, h, if col_theme.on_top { 1 } else { 4 }));
    pieces.extend(col.pieces);
    Built { w, h, pieces }
}

/// What a menu or panel stands on: with the frame, a drawer in the bar's colour attached to
/// `attach` (bit 1 top, 2 right, 4 bottom, 8 left); without it, a floating card.
pub fn card(t: &Theme, w: f32, h: f32, attach: u8) -> Piece {
    let mut card = Piece::new("card", w, h);
    if t.framed() {
        card.prims.push(Prim::Drawer { x: 0.0, y: 0.0, w, h, radius: t.round(14.0), attach, color: t.surface });
    } else {
        card.prims.push(Prim::Card { x: 0.0, y: 0.0, w, h, radius: t.radius });
    }
    card.pad = 14.0;
    card.blocks = true;
    card
}

impl Built {
    /// Stretches the card to `h` (the control centre runs the screen's height).
    pub fn stretch(&mut self, h: f32) {
        self.h = h;
        if let Some(card) = self.pieces.iter_mut().find(|p| p.key == "card") {
            card.h = h;
            for prim in &mut card.prims {
                if let Prim::Card { h: ch, .. } | Prim::Drawer { h: ch, .. } = prim {
                    *ch = h;
                }
            }
        }
    }

    /// Cuts the card down to `room` when the content is taller: what's below then scrolls.
    /// Returns the content's full height.
    pub fn fit(&mut self, room: f32) -> f32 {
        let content = self.h;
        if content <= room {
            return content;
        }
        self.h = room.round();
        if let Some(card) = self.pieces.iter_mut().find(|p| p.key == "card") {
            card.h = self.h;
            for prim in &mut card.prims {
                if let Prim::Card { h, .. } | Prim::Drawer { h, .. } = prim {
                    *h = self.h;
                }
            }
        }
        content
    }
}

fn close_after(command: Command) -> Action {
    Action::Both(Box::new(Action::Send(command)), Box::new(Action::CloseMenu))
}
