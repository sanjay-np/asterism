//! The season's scenes, on top of whatever falls. From December 1 to January 8 a small decorated
//! fir stands in the drift at the screen's left, its lights twinkling and its boughs whitening as
//! it catches snow, presents under it, and fireworks go up far off now and then: more and more
//! toward the New Year, a countdown in the fir's lights over the last ten seconds of the year and
//! a crowd of them after. From October 30 to dawn on November 1, jack-o'-lanterns glow in the
//! drift and ghosts rise out of it and fade.
//!
//! The things here have their own colours (a fir is green, a pumpkin orange), like the pets' coats.

use super::paint::{Canvas, Ink, WHITE};
use crate::transition::Chance;
use chrono::{Datelike, NaiveDateTime, Timelike};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Season {
    NewYear,
    Halloween,
}

/// The season the setting and the date ask for: "auto" goes by the calendar, "off" never,
/// "newyear" or "halloween" any day.
pub fn season(setting: &str, now: NaiveDateTime) -> Option<Season> {
    match setting.trim().to_lowercase().as_str() {
        "off" | "none" => None,
        "newyear" | "new year" | "christmas" | "winter" => Some(Season::NewYear),
        "halloween" => Some(Season::Halloween),
        _ => {
            let (m, d) = (now.month(), now.day());
            if m == 12 || (m == 1 && d <= 8) {
                Some(Season::NewYear)
            } else if (m == 10 && d >= 30) || (m == 11 && d == 1 && now.hour() < 6) {
                Some(Season::Halloween)
            } else {
                None
            }
        }
    }
}

/// What the scene needs to know of the screen.
pub struct Around {
    pub size: (f32, f32),
    pub floor: f32,
    /// How deep the snow lies at the fir's foot, and at each lantern.
    pub drift: f32,
    pub lantern_drift: [f32; 3],
    pub wind: f32,
    pub pointer: Option<(f32, f32)>,
    pub now: NaiveDateTime,
}

struct Spark {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    life: f32,
    full: f32,
    hue: usize,
}

struct Rocket {
    x: f32,
    y: f32,
    vy: f32,
    top: f32,
    hue: usize,
}

struct Ghost {
    x: f32,
    age: f32,
    life: f32,
    phase: f32,
}

pub struct Scene {
    pub season: Option<Season>,
    time: f32,
    chance: Chance,
    rockets: Vec<Rocket>,
    sparks: Vec<Spark>,
    next_rocket: f32,
    ghosts: Vec<Ghost>,
    next_ghost: f32,
    /// How white the fir's boughs are, 0 to 1, from the snow it catches.
    pub tree_snow: f32,
    /// How far the nearest present's lid is up, 0 to 1 (the pointer near it).
    lid: f32,
    /// The fir's sway, from the wind, eased.
    sway: f32,
}

/// The fir: its middle, from the screen's left, and its height.
pub const TREE_X: f32 = 96.0;
pub const TREE_H: f32 = 168.0;

/// Firework colours: warm white, gold, rose, sea green, sky blue, violet.
const FIRE: [Ink; 6] = [Ink::rgb(255, 244, 220), Ink::rgb(255, 205, 90), Ink::rgb(255, 120, 140), Ink::rgb(110, 230, 190), Ink::rgb(120, 180, 255), Ink::rgb(200, 140, 255)];
/// The fir's lights.
const BULBS: [Ink; 4] = [Ink::rgb(255, 92, 80), Ink::rgb(255, 205, 90), Ink::rgb(110, 165, 255), Ink::rgb(130, 225, 140)];
const NEEDLES: Ink = Ink::rgb(36, 92, 62);
const NEEDLES_SHADE: Ink = Ink::rgb(24, 66, 46);
const BARK: Ink = Ink::rgb(92, 60, 40);
const GOLD: Ink = Ink::rgb(255, 210, 96);
const PUMPKIN: Ink = Ink::rgb(226, 118, 34);
const GLOW: Ink = Ink::rgb(255, 196, 80);
const GHOST: Ink = Ink::rgb(242, 245, 255);
const EYES: Ink = Ink::rgb(36, 38, 56);

impl Scene {
    pub fn new(chance: Chance) -> Self {
        Self { season: None, time: 0.0, chance, rockets: Vec::new(), sparks: Vec::new(), next_rocket: 6.0, ghosts: Vec::new(), next_ghost: 4.0, tree_snow: 0.0, lid: 0.0, sway: 0.0 }
    }

    /// Something to draw, or about to be.
    pub fn shown(&self) -> bool {
        self.season.is_some() || !self.sparks.is_empty() || !self.ghosts.is_empty()
    }

    /// Where the fir is, for the falling snow it catches: a point inside its boughs.
    pub fn catches(&self, x: f32, y: f32, floor: f32) -> bool {
        if self.season != Some(Season::NewYear) {
            return false;
        }
        let top = floor - TREE_H;
        if y < top + 14.0 || y > floor - 22.0 {
            return false;
        }
        // The cone: half as wide as it is far down
        let half = (y - top) * 0.36;
        (x - TREE_X).abs() < half
    }

    /// The fir caught a flake.
    pub fn caught(&mut self) {
        self.tree_snow = (self.tree_snow + 0.004).min(1.0);
    }

    pub fn step(&mut self, dt: f32, around: &Around, melt: bool) {
        self.time += dt;
        self.sway += (around.wind.clamp(-80.0, 80.0) * 0.05 - self.sway) * (dt * 1.5).min(1.0);
        if melt {
            self.tree_snow = (self.tree_snow - dt * 0.0006).max(0.0);
        }
        match self.season {
            Some(Season::NewYear) => self.fireworks(dt, around),
            Some(Season::Halloween) => self.haunt(dt, around),
            None => {}
        }
        // Sparks and ghosts already out finish even once the season is over
        for s in &mut self.sparks {
            s.life -= dt;
            let drag = (1.0 - dt * 0.9).max(0.0);
            s.vx *= drag;
            s.vy = s.vy * drag + 30.0 * dt;
            s.x += s.vx * dt;
            s.y += s.vy * dt;
        }
        self.sparks.retain(|s| s.life > 0.0);
        for g in &mut self.ghosts {
            g.age += dt;
        }
        self.ghosts.retain(|g| g.age < g.life);
        // The lid of the present nearest the pointer lifts
        let near = self.season == Some(Season::NewYear) && around.pointer.is_some_and(|(x, y)| (x - TREE_X).abs() < 110.0 && y > around.floor - 90.0);
        self.lid += ((if near { 1.0 } else { 0.0 }) - self.lid) * (dt * 6.0).min(1.0);
    }

    /// How often one goes up: now and then through the season, more on New Year's Eve, a crowd
    /// at midnight.
    fn rocket_wait(&mut self, now: NaiveDateTime) -> f32 {
        let (m, d, h, min) = (now.month(), now.day(), now.hour(), now.minute());
        let (a, b) = match (m, d, h) {
            (12, 31, 23) if min == 59 && now.second() >= 50 => (0.25, 0.6),
            (1, 1, 0) if min < 5 => (0.25, 0.7),
            (12, 31, 23) | (1, 1, 0) => (1.5, 4.0),
            (12, 31, _) => (12.0, 30.0),
            _ => (45.0, 110.0),
        };
        a + (b - a) * self.chance.unit()
    }

    fn fireworks(&mut self, dt: f32, around: &Around) {
        let (w, h) = around.size;
        self.next_rocket -= dt;
        if self.next_rocket <= 0.0 && self.rockets.len() < 8 {
            self.next_rocket = self.rocket_wait(around.now);
            let x = w * (0.25 + 0.7 * self.chance.unit());
            let top = h * (0.1 + 0.25 * self.chance.unit());
            let hue = self.chance.below(FIRE.len() as u64) as usize;
            self.rockets.push(Rocket { x, y: h * 0.6, vy: -(h * 0.32 + 60.0 * self.chance.unit()), top, hue });
        }
        let mut burst = Vec::new();
        for r in &mut self.rockets {
            r.y += r.vy * dt;
            r.vy *= (1.0 - dt * 0.4).max(0.0);
            if r.y <= r.top || r.vy > -40.0 {
                burst.push((r.x, r.y, r.hue));
            }
        }
        self.rockets.retain(|r| !(r.y <= r.top || r.vy > -40.0));
        for (x, y, hue) in burst {
            let n = 34 + self.chance.below(26) as usize;
            let speed = 45.0 + 45.0 * self.chance.unit();
            // Now and then a second colour mixed in
            let other = if self.chance.unit() < 0.35 { self.chance.below(FIRE.len() as u64) as usize } else { hue };
            for i in 0..n {
                let a = i as f32 / n as f32 * std::f32::consts::TAU + self.chance.unit() * 0.2;
                let v = speed * (0.75 + 0.25 * self.chance.unit());
                let full = 1.3 + 0.8 * self.chance.unit();
                self.sparks.push(Spark { x, y, vx: a.cos() * v, vy: a.sin() * v, life: full, full, hue: if i % 3 == 0 { other } else { hue } });
            }
        }
    }

    fn haunt(&mut self, dt: f32, around: &Around) {
        self.next_ghost -= dt;
        if self.next_ghost <= 0.0 && self.ghosts.len() < 2 {
            self.next_ghost = 14.0 + 20.0 * self.chance.unit();
            let at = LANTERNS[self.chance.below(LANTERNS.len() as u64) as usize].0;
            let x = around.size.0 * at + 40.0 * (self.chance.unit() - 0.5);
            self.ghosts.push(Ghost { x, age: 0.0, life: 7.0 + 3.0 * self.chance.unit(), phase: self.chance.unit() * 6.0 });
        }
    }

    /// Far off, behind what falls near: the fireworks.
    pub fn draw_back(&self, c: &mut Canvas) {
        for r in &self.rockets {
            let ink = FIRE[r.hue].alpha(0.8);
            c.line((r.x, r.y + 14.0), (r.x, r.y), 1.4, ink, true);
            c.dot(r.x, r.y, 1.4, ink, 0.3);
        }
        for s in &self.sparks {
            let k = (s.life / s.full).clamp(0.0, 1.0);
            let ink = FIRE[s.hue];
            c.dot(s.x, s.y, 3.6, ink.alpha(0.16 * k), 1.0);
            c.dot(s.x, s.y, 1.2, ink.lighter(0.3).alpha(0.9 * k), 0.4);
        }
    }

    /// Standing in the drift: the fir and its presents, the lanterns.
    /// Drawn once and kept until `look` changes (`lit` false), or every frame over that (`lit`):
    /// the fir's lights, the lanterns' glow.
    pub fn draw_ground(&self, c: &mut Canvas, around: &Around, lit: bool) {
        match self.season {
            Some(Season::NewYear) => self.draw_tree(c, around, lit),
            Some(Season::Halloween) => self.draw_lanterns(c, around, lit),
            None => {}
        }
    }

    /// What the still part of the scene looks like, roughly: when it changes, it's drawn again.
    pub fn look(&self) -> (u8, i32, i32, i32) {
        (self.season.map_or(0, |s| s as u8 + 1), (self.tree_snow * 20.0).round() as i32, (self.sway * 2.0).round() as i32, (self.lid * 6.0).round() as i32)
    }

    /// The fir's lean, in half pixels (so it's drawn again only when it shows).
    fn lean(&self) -> f32 {
        (self.sway * 2.0).round() / 2.0
    }

    /// In front of everything: ghosts, and the countdown.
    pub fn draw_front(&self, c: &mut Canvas, around: &Around) {
        for g in &self.ghosts {
            draw_ghost(c, g, around.floor - around.drift * 0.5, self.time);
        }
        if self.season == Some(Season::NewYear) {
            let now = around.now;
            let words = if now.month() == 12 && now.day() == 31 && now.hour() == 23 && now.minute() == 59 && now.second() >= 50 {
                Some((60 - now.second()).to_string())
            } else if now.month() == 1 && now.day() == 1 && now.hour() == 0 && now.minute() == 0 && now.second() < 8 {
                Some(now.year().to_string())
            } else {
                None
            };
            if let Some(words) = words {
                draw_bulb_digits(c, &words, TREE_X, around.floor - TREE_H - 60.0, self.time);
            }
        }
    }

    fn draw_tree(&self, c: &mut Canvas, around: &Around, lit: bool) {
        let base = around.floor - (around.drift - 3.0).max(0.0);
        let top = base - TREE_H;
        let sway = self.lean();
        // Presents first, behind the lowest boughs
        let presents = [(-62.0, 26.0, 20.0, Ink::rgb(196, 48, 56), GOLD), (34.0, 22.0, 17.0, Ink::rgb(60, 104, 196), Ink::rgb(240, 240, 250)), (58.0, 18.0, 14.0, Ink::rgb(230, 200, 90), Ink::rgb(196, 48, 56))];
        for (i, (dx, w, h, ink, ribbon)) in presents.into_iter().enumerate().filter(|_| !lit) {
            let (x, y) = (TREE_X + dx, base - h);
            c.rect(x, y, w, h, 2.0, ink);
            c.rect(x + w / 2.0 - 2.0, y, 4.0, h, 0.0, ribbon);
            // The first one's lid comes up a little when the pointer's near, and something peeks
            let lift = if i == 0 { self.lid * 7.0 } else { 0.0 };
            if lift > 0.5 {
                let wave = (self.time * 9.0).sin() * 2.5;
                c.oval(x + w / 2.0 + wave, y - lift * 0.6, 4.5, 4.0, Ink::rgb(214, 60, 60));
                c.oval(x + w / 2.0 + wave, y - lift * 0.6 + 3.0, 4.6, 1.6, WHITE);
            }
            c.rect(x - 2.0, y - 4.0 - lift, w + 4.0, 5.0, 1.5, ink.darker(0.12));
            c.rect(x + w / 2.0 - 2.0, y - 4.0 - lift, 4.0, 5.0, 0.0, ribbon);
            c.oval(x + w / 2.0 - 4.0, y - 6.0 - lift, 3.5, 2.2, ribbon);
            c.oval(x + w / 2.0 + 4.0, y - 6.0 - lift, 3.5, 2.2, ribbon);
        }
        if !lit {
            c.rect(TREE_X - 7.0, base - 26.0, 14.0, 26.0, 2.0, BARK);
        }
        // Four tiers, the top ones narrower and swaying more
        let tiers = 4;
        for i in 0..tiers {
            let k = i as f32 / tiers as f32;
            let foot = base - 20.0 - i as f32 * (TREE_H - 40.0) / tiers as f32;
            let half = 62.0 * (1.0 - k * 0.72);
            let apex = foot - 46.0 - (1.0 - k) * 6.0;
            let lean = sway * (i as f32 + 1.0) / tiers as f32;
            let (l, r, a) = ((TREE_X - half + lean * 0.4, foot), (TREE_X + half + lean * 0.4, foot), (TREE_X + lean, apex));
            if !lit {
                c.triangle(l, r, a, NEEDLES);
                // The far side in shade
                c.triangle(((l.0 + r.0) / 2.0 + lean * 0.2, foot), r, a, NEEDLES_SHADE);
            }
            // Snow on the boughs: a cap at the top and along the lower edge's ends
            if !lit && self.tree_snow > 0.02 {
                let s = self.tree_snow;
                let snow = WHITE.alpha(0.92);
                let cap = 0.32 * s;
                c.triangle((a.0 + (l.0 - a.0) * cap, a.1 + (l.1 - a.1) * cap), (a.0 + (r.0 - a.0) * cap, a.1 + (r.1 - a.1) * cap), a, snow);
                c.oval(l.0 + 6.0, foot - 1.0, 7.0 * s + 1.0, 2.0 * s + 0.6, snow);
                c.oval(r.0 - 6.0, foot - 1.0, 7.0 * s + 1.0, 2.0 * s + 0.6, snow);
            }
            // A swag of lights across the tier
            let bulbs = if lit { 5 + (tiers - i) * 2 } else { 0 };
            for b in 0..bulbs {
                let t = (b as f32 + 0.5) / bulbs as f32;
                // Hanging lowest in the middle
                let y = foot - 14.0 + 7.0 * (1.0 - (2.0 * t - 1.0).powi(2)) - (foot - apex) * 0.12;
                let width_here = half * ((y - apex) / (foot - apex)).clamp(0.0, 1.0);
                let x = TREE_X + lean * 0.7 + (2.0 * t - 1.0) * width_here * 0.88;
                let n = i * 17 + b;
                let ink = BULBS[n % BULBS.len()];
                let glow = 0.45 + 0.55 * (self.time * (1.3 + (n % 5) as f32 * 0.35) + n as f32 * 1.7).sin().powi(2);
                c.dot(x, y, 4.6, ink.alpha(0.22 * glow), 1.0);
                c.dot(x, y, 1.7, ink.lighter(0.25 * glow), 0.4);
            }
        }
        // The star
        let (sx, sy) = (TREE_X + sway, top + 2.0);
        if lit {
            c.dot(sx, sy, 11.0, GOLD.alpha(0.16 + 0.06 * (self.time * 2.0).sin()), 1.0);
        } else {
            star(c, sx, sy, 8.5, 3.6, GOLD);
        }
    }

    fn draw_lanterns(&self, c: &mut Canvas, around: &Around, lit: bool) {
        for (i, (at, r)) in LANTERNS.into_iter().enumerate() {
            let x = around.size.0 * at;
            let floor = around.floor - (around.lantern_drift[i] - 4.0).max(0.0);
            let y = floor - r * 0.8;
            // A candle's flicker: two quick waves and a slow one
            let t = self.time + i as f32 * 3.1;
            let flicker = 0.72 + 0.14 * (t * 11.0).sin() * (t * 7.3).sin() + 0.14 * (t * 1.7).sin();
            if lit {
                c.dot(x, y, r * 2.4, GLOW.alpha(0.13 * flicker), 1.0);
            } else {
                c.oval(x, y, r * 1.15, r, PUMPKIN);
                c.oval(x - r * 0.45, y, r * 0.5, r * 0.96, PUMPKIN.darker(0.12));
                c.oval(x + r * 0.45, y, r * 0.5, r * 0.96, PUMPKIN.darker(0.12));
                c.oval(x, y, r * 0.42, r * 0.98, PUMPKIN.lighter(0.06));
                c.rect(x - r * 0.1, y - r * 1.25, r * 0.2, r * 0.38, 1.0, Ink::rgb(96, 104, 44));
            }
            // The carved face, lit from inside (and kept dark under it, in the still part)
            let light = if lit { GLOW.lighter(0.25 * flicker).alpha(0.75 + 0.25 * flicker) } else { PUMPKIN.darker(0.55) };
            let (ey, ew) = (y - r * 0.22, r * 0.24);
            for side in [-1.0, 1.0] {
                let ex = x + side * r * 0.42;
                c.triangle((ex - ew, ey + ew * 0.7), (ex + ew, ey + ew * 0.7), (ex, ey - ew * 0.8), light);
            }
            c.triangle((x - r * 0.12, y + r * 0.12), (x + r * 0.12, y + r * 0.12), (x, y - r * 0.08), light);
            // A grin with two teeth
            let (my, mw) = (y + r * 0.45, r * 0.62);
            c.oval(x, my, mw, r * 0.2, light);
            if lit {
                c.rect(x - mw * 0.35, my - r * 0.21, r * 0.16, r * 0.14, 0.0, PUMPKIN);
                c.rect(x + mw * 0.2, my + r * 0.08, r * 0.16, r * 0.14, 0.0, PUMPKIN);
            }
        }
    }
}

/// The lanterns' places (a share of the screen's width) and sizes.
pub const LANTERNS: [(f32, f32); 3] = [(0.07, 17.0), (0.36, 14.0), (0.8, 20.0)];

fn star(c: &mut Canvas, x: f32, y: f32, outer: f32, inner: f32, ink: Ink) {
    let point = |i: usize, r: f32| {
        let a = -std::f32::consts::FRAC_PI_2 + i as f32 * std::f32::consts::PI / 5.0;
        (x + a.cos() * r, y + a.sin() * r)
    };
    for k in 0..5 {
        let (o, a, b) = (point(2 * k, outer), point(2 * k + 9, inner), point(2 * k + 1, inner));
        c.triangle((x, y), a, o, ink);
        c.triangle((x, y), o, b, ink);
    }
}

fn draw_ghost(c: &mut Canvas, g: &Ghost, floor: f32, time: f32) {
    let k = g.age / g.life;
    // Up out of the drift, easing, and fading in and out
    let rise = 1.0 - (1.0 - (k * 1.4).min(1.0)).powi(3);
    let alpha = (std::f32::consts::PI * k).sin().min(0.85);
    let x = g.x + (time * 1.3 + g.phase).sin() * 10.0 * rise;
    let y = floor - 30.0 - rise * 150.0;
    let body = GHOST.alpha(alpha);
    c.oval(x, y, 15.0, 16.0, body);
    c.rect(x - 15.0, y, 30.0, 18.0, 0.0, body);
    for i in 0..3 {
        let bob = (time * 5.0 + i as f32 * 2.0 + g.phase).sin() * 2.0;
        c.oval(x - 10.0 + i as f32 * 10.0, y + 18.0 + bob, 5.2, 4.5, body);
    }
    let eyes = EYES.alpha(alpha);
    c.oval(x - 5.5, y - 3.0, 2.6, 3.6, eyes);
    c.oval(x + 5.5, y - 3.0, 2.6, 3.6, eyes);
    c.oval(x, y + 6.0, 2.4, 3.0 + (time * 3.0).sin().abs(), eyes);
}

/// Digits written in lights, 3 by 5 bulbs each.
fn draw_bulb_digits(c: &mut Canvas, words: &str, middle: f32, top: f32, time: f32) {
    const GLYPHS: [[u8; 5]; 10] = [
        [0b111, 0b101, 0b101, 0b101, 0b111],
        [0b010, 0b110, 0b010, 0b010, 0b111],
        [0b111, 0b001, 0b111, 0b100, 0b111],
        [0b111, 0b001, 0b011, 0b001, 0b111],
        [0b101, 0b101, 0b111, 0b001, 0b001],
        [0b111, 0b100, 0b111, 0b001, 0b111],
        [0b111, 0b100, 0b111, 0b101, 0b111],
        [0b111, 0b001, 0b010, 0b010, 0b010],
        [0b111, 0b101, 0b111, 0b101, 0b111],
        [0b111, 0b101, 0b111, 0b001, 0b111],
    ];
    let gap = 12.0;
    let digits: Vec<usize> = words.chars().filter_map(|ch| ch.to_digit(10)).map(|d| d as usize).collect();
    let width = digits.len() as f32 * 4.0 * gap - gap;
    let left = (middle - width / 2.0).max(8.0);
    for (n, d) in digits.into_iter().enumerate() {
        for (row, bits) in GLYPHS[d].iter().enumerate() {
            for col in 0..3 {
                if bits & (0b100 >> col) == 0 {
                    continue;
                }
                let (x, y) = (left + (n as f32 * 4.0 + col as f32) * gap, top + row as f32 * gap);
                let i = n * 15 + row * 3 + col;
                let glow = 0.7 + 0.3 * (time * 3.0 + i as f32).sin();
                c.dot(x, y, 6.5, GOLD.alpha(0.25 * glow), 1.0);
                c.dot(x, y, 3.0, GOLD.lighter(0.3), 0.4);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;

    fn at(y: i32, m: u32, d: u32, h: u32, min: u32, s: u32) -> NaiveDateTime {
        NaiveDate::from_ymd_opt(y, m, d).unwrap().and_hms_opt(h, min, s).unwrap()
    }

    #[test]
    fn seasons_follow_the_calendar() {
        assert_eq!(season("auto", at(2026, 12, 1, 9, 0, 0)), Some(Season::NewYear));
        assert_eq!(season("auto", at(2027, 1, 8, 23, 0, 0)), Some(Season::NewYear));
        assert_eq!(season("auto", at(2027, 1, 9, 0, 0, 0)), None);
        assert_eq!(season("auto", at(2026, 10, 30, 0, 0, 0)), Some(Season::Halloween));
        assert_eq!(season("auto", at(2026, 11, 1, 5, 59, 0)), Some(Season::Halloween));
        assert_eq!(season("auto", at(2026, 11, 1, 6, 0, 0)), None, "gone at dawn");
        assert_eq!(season("auto", at(2026, 6, 1, 12, 0, 0)), None);
        assert_eq!(season("off", at(2026, 12, 24, 12, 0, 0)), None);
        assert_eq!(season("halloween", at(2026, 6, 1, 12, 0, 0)), Some(Season::Halloween));
        assert_eq!(season("newyear", at(2026, 6, 1, 12, 0, 0)), Some(Season::NewYear));
    }

    #[test]
    fn fireworks_crowd_in_at_midnight() {
        let mut scene = Scene::new(Chance::new(3));
        let mean = |scene: &mut Scene, now| (0..50).map(|_| scene.rocket_wait(now)).sum::<f32>() / 50.0;
        let early = mean(&mut scene, at(2026, 12, 10, 20, 0, 0));
        let eve = mean(&mut scene, at(2026, 12, 31, 20, 0, 0));
        let midnight = mean(&mut scene, at(2026, 12, 31, 23, 59, 55));
        assert!(early > 40.0 && eve < 35.0 && midnight < 1.0, "{early} {eve} {midnight}");
    }

    #[test]
    fn the_fir_catches_snow_only_in_its_boughs() {
        let mut scene = Scene::new(Chance::new(1));
        scene.season = Some(Season::NewYear);
        let floor = 1000.0;
        assert!(scene.catches(TREE_X, floor - 80.0, floor));
        assert!(!scene.catches(TREE_X + 120.0, floor - 80.0, floor), "beside it");
        assert!(!scene.catches(TREE_X, floor - TREE_H - 20.0, floor), "above the star");
        scene.season = Some(Season::Halloween);
        assert!(!scene.catches(TREE_X, floor - 80.0, floor), "no fir at Halloween");
    }

    #[test]
    fn ghosts_come_and_go() {
        let mut scene = Scene::new(Chance::new(5));
        scene.season = Some(Season::Halloween);
        let around = Around { size: (1920.0, 1080.0), floor: 1080.0, drift: 10.0, lantern_drift: [10.0; 3], wind: 0.0, pointer: None, now: at(2026, 10, 31, 22, 0, 0) };
        let mut most = 0;
        for _ in 0..(60 * 30) {
            scene.step(1.0 / 30.0, &around, true);
            most = most.max(scene.ghosts.len());
        }
        assert!((1..=2).contains(&most), "{most}");
        scene.season = None;
        for _ in 0..(15 * 30) {
            scene.step(1.0 / 30.0, &around, true);
        }
        assert!(scene.ghosts.is_empty() && !scene.shown(), "they go when the season does");
    }
}
