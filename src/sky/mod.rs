//! Weather on the screen: snow, rain, autumn leaves or cherry petals falling over the desktop,
//! each piece at its own pace and depth and swayed by a breeze (or the real wind, when it follows
//! the weather). What falls settles: snow piles up along the foot of the screen, on the dock and
//! on windows' tops and slumps to a natural slope; leaves and petals lie in heaps of themselves;
//! rain splashes. A window that moves or closes sheds its snow in lumps that burst where they
//! land; the pointer sweeps a drift aside where the shell sees it. With `melt`, what lies thaws
//! or withers slowly, so it never takes over the screen. And the season's scenes (`season`).
//!
//! Pure: `Sky::step` moves it on and `Sky::draw` paints it; the app (`app/sky.rs`) gives it
//! the screen as it is each frame. What falls has its own colours (snow is white, leaves are
//! russet), like the pets' coats.

pub mod paint;
pub mod season;

use crate::transition::Chance;
use paint::{Band, Canvas, Ink, Tiles, WHITE};
use season::{Around, Scene, Season};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Snow,
    Rain,
    Leaves,
    Petals,
}

impl Kind {
    pub fn from_name(name: &str) -> Option<Kind> {
        match name.trim().to_lowercase().as_str() {
            "snow" => Some(Kind::Snow),
            "rain" => Some(Kind::Rain),
            "leaves" | "autumn" => Some(Kind::Leaves),
            "petals" | "blossom" | "cherry" => Some(Kind::Petals),
            _ => None,
        }
    }

    /// How many fall at once on a 1920 × 1080 screen at the usual amount.
    fn crowd(self) -> f32 {
        match self {
            Kind::Snow => 230.0,
            Kind::Rain => 320.0,
            Kind::Leaves => 30.0,
            Kind::Petals => 46.0,
        }
    }
}

/// What falls for a setting, and how much (1 the usual): "weather" goes by what's falling
/// outside (nothing while it's dry, or when the weather isn't known).
pub fn falling(setting: &str, weather: &crate::weather::Weather) -> Option<(Kind, f32)> {
    match setting.trim().to_lowercase().as_str() {
        "weather" => weather.available.then(|| from_code(weather.code)).flatten(),
        other => Kind::from_name(other).map(|k| (k, 1.0)),
    }
}

/// What a WMO weather code drops, and how hard.
pub fn from_code(code: u8) -> Option<(Kind, f32)> {
    Some(match code {
        51 | 56 => (Kind::Rain, 0.35),
        53 => (Kind::Rain, 0.5),
        55 | 57 => (Kind::Rain, 0.7),
        61 | 66 | 80 => (Kind::Rain, 0.6),
        63 | 81 => (Kind::Rain, 1.0),
        65 | 67 | 82 => (Kind::Rain, 1.5),
        95 | 96 | 99 => (Kind::Rain, 1.6),
        71 | 77 | 85 => (Kind::Snow, 0.6),
        73 => (Kind::Snow, 1.0),
        75 | 86 => (Kind::Snow, 1.6),
        _ => return None,
    })
}

/// A top edge things settle on: a window's, the dock's. Known by `key` from frame to frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ledge {
    pub key: u64,
    pub x: f32,
    pub y: f32,
    pub w: f32,
}

/// The screen as it is this frame.
pub struct World {
    pub size: (f32, f32),
    /// Where the ground is (the foot of the screen, or the top of a bar down there).
    pub floor: f32,
    pub ledges: Vec<Ledge>,
    /// What falls now, and how much (`falling`); None lets what's in the air land and nothing more.
    pub falling: Option<(Kind, f32)>,
    /// `[sky] amount` as a share, 0.1 to 3 (0.5 the usual; past 1, a storm).
    pub amount: f32,
    /// The real wind, in logical pixels a second, when it follows the weather.
    pub wind: Option<f32>,
    /// The pointer, where the shell saw it just now.
    pub pointer: Option<(f32, f32)>,
    pub settle: bool,
    pub melt: bool,
    pub season: Option<Season>,
    pub now: chrono::NaiveDateTime,
    /// The pets on this screen: they leave tracks, and snowballs hit them.
    pub walkers: Vec<Walker>,
}

/// A pet, as the sky sees it: where its feet are, how fast it's going (signed), how big it is
/// (1 a cat), and which it is (`key`, handed back when a snowball hits it).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Walker {
    pub key: usize,
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub size: f32,
}

/// The width of a drift's column.
const STEP: f32 = 3.0;

#[derive(Clone, Copy, Debug, PartialEq)]
enum What {
    /// Falling as it does: a flake, a drop, a leaf, a petal.
    Fall(Kind),
    /// A lump of snow off a window, bursting where it lands.
    Clump,
    /// Powder thrown up by a sweep or a burst lump.
    Powder,
    /// A raindrop's splash.
    Splash,
    /// A snowball, thrown.
    Ball,
}

#[derive(Clone, Debug)]
struct Mote {
    what: What,
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    size: f32,
    /// Far (0) to near (1): far ones are smaller, slower, fainter, and pass windows by.
    depth: f32,
    phase: f32,
    angle: f32,
    spin: f32,
    /// A leaf's tumble, round its length.
    turn: f32,
    hue: u8,
    /// Seconds left, for what doesn't last (powder, splashes).
    life: f32,
    /// A shove on top of how it falls (the pointer's wake, a puff), dying away.
    push: (f32, f32),
}

/// A leaf or a petal lying in a heap.
#[derive(Clone, Debug)]
struct Rest {
    kind: Kind,
    x: f32,
    /// Its middle, above the pile's edge.
    lift: f32,
    angle: f32,
    face: f32,
    size: f32,
    hue: u8,
    age: f32,
    /// How long it lies before it withers away (with `melt`).
    lasts: f32,
    /// The version of what lies that first draws it: till then it's drawn with what moves, so
    /// it doesn't vanish between landing and being drawn in with the rest.
    from: u64,
    /// Taken away (the heap was full): gone from this version of what lies on.
    gone: Option<u64>,
}

/// What lies on the ground or a ledge.
#[derive(Clone, Debug)]
struct Pile {
    key: u64,
    x: f32,
    y: f32,
    w: f32,
    /// Snow's (or a heap's) height, one every `STEP` along it.
    cols: Vec<f32>,
    rests: Vec<Rest>,
}

/// The ground's key: no window has it.
const GROUND: u64 = 0;

impl Pile {
    fn new(key: u64, x: f32, y: f32, w: f32) -> Self {
        let n = (w / STEP).ceil().max(1.0) as usize + 1;
        Self { key, x, y, w, cols: vec![0.0; n], rests: Vec::new() }
    }

    fn holds(&self, x: f32) -> bool {
        x >= self.x && x < self.x + self.w
    }

    /// How high it lies at x.
    fn height(&self, x: f32) -> f32 {
        let along = ((x - self.x) / STEP).max(0.0);
        let i = (along.floor() as usize).min(self.cols.len() - 1);
        let j = (i + 1).min(self.cols.len() - 1);
        let k = along - along.floor();
        self.cols[i] + (self.cols[j] - self.cols[i]) * k
    }

    fn add(&mut self, x: f32, amount: f32, cap: f32) {
        let i = (((x - self.x) / STEP).round().max(0.0) as usize).min(self.cols.len() - 1);
        for (j, share) in [(i.wrapping_sub(1), 0.25), (i, 0.5), (i + 1, 0.25)] {
            if let Some(h) = self.cols.get_mut(j) {
                *h = (*h + amount * share).min(cap);
            }
        }
    }

    /// Snow slides till no slope is steeper than it holds, and runs off a ledge's ends.
    fn slump(&mut self, ends: bool) {
        let most = 1.9;
        for _ in 0..2 {
            for i in 0..self.cols.len().saturating_sub(1) {
                let d = self.cols[i] - self.cols[i + 1];
                if d.abs() > most {
                    let m = (d.abs() - most) * 0.3;
                    if d > 0.0 {
                        self.cols[i] -= m;
                        self.cols[i + 1] += m;
                    } else {
                        self.cols[i] += m;
                        self.cols[i + 1] -= m;
                    }
                }
            }
        }
        // And it softens: each column shares a little with its neighbours (nothing is lost), so
        // the flakes landing one by one don't leave it toothed
        let n = self.cols.len();
        if n > 2 {
            let mut last = self.cols[0];
            for i in 1..n - 1 {
                let here = self.cols[i];
                self.cols[i] += 0.12 * (last + self.cols[i + 1] - 2.0 * here);
                last = here;
            }
        }
        if ends {
            for (i, h) in self.cols.iter_mut().enumerate() {
                let from_end = i.min(n - 1 - i) as f32;
                *h = h.min(1.0 + from_end * 1.4);
            }
        }
    }

    #[cfg(test)]
    fn snow(&self) -> f32 {
        self.cols.iter().sum::<f32>() * STEP
    }

    fn empty(&self) -> bool {
        self.rests.is_empty() && self.cols.iter().all(|&h| h < 0.05)
    }
}

pub struct Sky {
    motes: Vec<Mote>,
    ground: Pile,
    ledges: Vec<Pile>,
    time: f32,
    chance: Chance,
    /// New ones due, piling up between frames.
    due: f32,
    size: (f32, f32),
    /// What fell last frame: a new kind starts with the air already full.
    last: Option<Kind>,
    pointer: Option<(f32, f32)>,
    pub scene: Scene,
    /// The wind this frame, for the scene.
    wind: f32,
    /// What lies (drifts, heaps, the season's scene) is drawn once and kept until this changes:
    /// at most twice a second as things land and melt, at once when something is swept, shed or
    /// cleared away.
    version: u64,
    stirred: bool,
    urgent: bool,
    since: f32,
    look: (u8, i32, i32, i32),
    /// The storm's strength this frame (`World::amount`): past 1 the gusts grow.
    storm: f32,
    /// Pets a snowball hit since the app last asked (`take_hits`).
    hits: Vec<usize>,
    /// A pet walked through what lies: it's drawn again sooner, so its tracks keep up.
    trod: bool,
}

/// What's kept from frame to frame for painting: the still parts, drawn in bands.
pub struct Kept {
    bands: Vec<Band>,
    version: u64,
    opacity: f32,
    scale: f32,
    size: (i32, i32),
    /// The tiles the bands cover.
    tiles: Tiles,
}

impl Default for Kept {
    fn default() -> Self {
        Self { bands: Vec::new(), version: u64::MAX, opacity: 0.0, scale: 0.0, size: (0, 0), tiles: Tiles::default() }
    }
}

/// What a buffer holds (or the compositor shows): the tiles moving things were drawn on, the
/// tiles of the still bands, and which bands those were.
#[derive(Clone, Debug)]
pub struct Held {
    moving: Tiles,
    still: Tiles,
    version: u64,
}

impl Default for Held {
    fn default() -> Self {
        Self { moving: Tiles::default(), still: Tiles::default(), version: u64::MAX }
    }
}

/// Snow colours: the flakes, a drift's body and its rim.
const FLAKE: Ink = Ink::rgb(246, 249, 255);
const DRIFT: Ink = Ink::rgb(232, 238, 248);
const RAIN: Ink = Ink::rgb(196, 212, 232);
/// Autumn: russet, orange, ochre, maroon, tan, olive.
const LEAVES: [Ink; 6] = [Ink::rgb(196, 82, 38), Ink::rgb(224, 138, 44), Ink::rgb(206, 164, 56), Ink::rgb(150, 58, 40), Ink::rgb(178, 110, 50), Ink::rgb(128, 130, 52)];
/// Cherry blossom pinks.
const PETALS: [Ink; 4] = [Ink::rgb(250, 202, 216), Ink::rgb(246, 184, 202), Ink::rgb(253, 224, 232), Ink::rgb(238, 168, 190)];
const WILTED: Ink = Ink::rgb(160, 118, 92);

impl Sky {
    pub fn new(mut chance: Chance) -> Self {
        let scene_chance = Chance::new(chance.next());
        Self { motes: Vec::new(), ground: Pile::new(GROUND, 0.0, 0.0, 1.0), ledges: Vec::new(), time: 0.0, chance, due: 0.0, size: (0.0, 0.0), last: None, pointer: None, scene: Scene::new(scene_chance), wind: 0.0, version: 0, stirred: false, urgent: false, since: 0.0, look: (0, 0, 0, 0), storm: 0.5, hits: Vec::new(), trod: false }
    }

    /// Anything to show, now or soon.
    pub fn busy(&self) -> bool {
        !self.motes.is_empty() || !self.ground.empty() || self.ledges.iter().any(|p| !p.empty()) || self.scene.shown()
    }

    /// How soon the next frame is wanted: as often as allowed while things move, a few times a
    /// second for the season's lights alone, now and then while a drift only melts.
    pub fn delay(&self, frame: f32) -> Option<f32> {
        if !self.motes.is_empty() {
            Some(frame)
        } else if self.scene.shown() {
            Some(frame.max(1.0 / 12.0))
        } else if self.busy() {
            Some(2.0)
        } else {
            None
        }
    }

    /// Everything that lies is gone at once.
    pub fn clear(&mut self) {
        self.urgent = true;
        self.ground = Pile::new(GROUND, 0.0, self.ground.y, self.ground.w);
        for pile in &mut self.ledges {
            *pile = Pile::new(pile.key, pile.x, pile.y, pile.w);
        }
        self.motes.retain(|m| matches!(m.what, What::Fall(_)));
        self.scene.tree_snow = 0.0;
    }

    /// Takes the ledges as they are now. One gone or moved sheds what lay on it (`quietly`: it
    /// just goes, as when another workspace comes and the windows with it).
    pub fn set_ledges(&mut self, ledges: &[Ledge], quietly: bool) {
        let old = std::mem::take(&mut self.ledges);
        if old.len() != ledges.len() || old.iter().any(|p| !ledges.iter().any(|l| l.key == p.key && (l.x - p.x).abs() < 1.5 && (l.y - p.y).abs() < 1.5 && (l.w - p.w).abs() < 1.5)) {
            self.urgent = true;
        }
        for pile in old {
            let now = ledges.iter().find(|l| l.key == pile.key);
            let same = now.is_some_and(|l| (l.x - pile.x).abs() < 1.5 && (l.y - pile.y).abs() < 1.5 && (l.w - pile.w).abs() < 1.5);
            if same {
                self.ledges.push(pile);
            } else if !quietly {
                self.shed(pile);
            }
        }
        for l in ledges {
            if l.w >= 8.0 && !self.ledges.iter().any(|p| p.key == l.key) {
                self.ledges.push(Pile::new(l.key, l.x, l.y, l.w));
            }
        }
    }

    /// What lay on a ledge falls: snow in lumps, leaves and petals one by one.
    fn shed(&mut self, pile: Pile) {
        let per = 4;
        for (n, chunk) in pile.cols.chunks(per).enumerate() {
            let h = chunk.iter().sum::<f32>() / chunk.len() as f32;
            if h < 0.6 {
                continue;
            }
            let x = pile.x + (n * per) as f32 * STEP + STEP * per as f32 / 2.0;
            let size = (h * 0.9 + 1.2).clamp(1.5, 6.0);
            let vx = (self.chance.unit() - 0.5) * 30.0;
            self.motes.push(Mote { what: What::Clump, x, y: pile.y - h / 2.0, vx, vy: self.chance.unit() * 20.0, size, depth: 1.0, phase: 0.0, angle: 0.0, spin: 0.0, turn: 0.0, hue: 0, life: 10.0, push: (0.0, 0.0) });
        }
        for r in pile.rests {
            let mut m = self.mote(r.kind, r.x, pile.y - r.lift);
            m.vy *= 0.4;
            m.hue = r.hue;
            self.motes.push(m);
        }
    }

    /// A new one of a kind at (x, y), with its own pace, depth and look.
    fn mote(&mut self, kind: Kind, x: f32, y: f32) -> Mote {
        let c = &mut self.chance;
        let depth = c.unit().powf(0.7);
        let (size, vy) = match kind {
            Kind::Snow => {
                let size = 0.7 + depth * 2.3 + c.unit() * 0.6;
                (size, 22.0 + depth * 38.0 + c.unit() * 14.0)
            }
            Kind::Rain => (0.9 + depth * 0.9, 620.0 + depth * 520.0 + c.unit() * 120.0),
            Kind::Leaves => (11.0 + depth * 6.0 + c.unit() * 3.0, 38.0 + depth * 22.0 + c.unit() * 10.0),
            Kind::Petals => (6.0 + depth * 3.5 + c.unit() * 1.5, 26.0 + depth * 18.0 + c.unit() * 8.0),
        };
        let hue = match kind {
            Kind::Leaves => c.below(LEAVES.len() as u64) as u8,
            Kind::Petals => c.below(PETALS.len() as u64) as u8,
            _ => 0,
        };
        Mote {
            what: What::Fall(kind),
            x,
            y,
            vx: 0.0,
            vy,
            size,
            depth,
            phase: c.unit() * std::f32::consts::TAU,
            angle: c.unit() * std::f32::consts::TAU,
            spin: (c.unit() - 0.5) * 2.4,
            turn: c.unit() * std::f32::consts::TAU,
            hue,
            life: 0.0,
            push: (0.0, 0.0),
        }
    }

    /// The breeze: the wind's own (or a light one) with slow gusts over it.
    fn breeze(&self, wind: Option<f32>) -> f32 {
        let t = self.time;
        let base = wind.unwrap_or(7.0);
        // A storm blows harder, in gusts
        let gust = 1.0 + (self.storm - 1.0).max(0.0) * 1.4;
        base * gust.sqrt() + gust * (12.0 * (t * 0.11 + 1.3).sin() + 7.0 * (t * 0.37).sin() * (t * 0.07).sin())
    }

    pub fn step(&mut self, dt: f32, world: &World) {
        let dt = dt.clamp(0.0, 0.1);
        self.time += dt;
        let (w, h) = world.size;
        // A new size or ground: what lay there goes
        if self.size != world.size || (self.ground.y - world.floor).abs() > 0.5 {
            self.urgent = true;
            self.size = world.size;
            self.ground = Pile::new(GROUND, 0.0, world.floor, w);
            self.motes.retain(|m| m.x < w + 80.0 && m.y < h + 40.0);
        }
        self.storm = world.amount;
        let wind = self.breeze(world.wind);
        self.wind = wind;
        self.fall(dt, world, wind);
        self.travel(dt, world, wind);
        self.lie(dt, world);
        if let (Some(p), Some(last)) = (world.pointer, self.pointer) {
            let (vx, vy) = ((p.0 - last.0) / dt.max(0.001), (p.1 - last.1) / dt.max(0.001));
            let v = (vx.clamp(-1500.0, 1500.0), vy.clamp(-1500.0, 1500.0));
            if (p.0 - last.0).abs() + (p.1 - last.1).abs() > 0.5 {
                self.wake(p, v, dt);
                if self.sweep(p, v) {
                    self.urgent = true;
                }
            }
        }
        self.trample(dt, world);
        self.pointer = world.pointer;
        self.scene.season = world.season;
        let around = self.around(world);
        self.scene.step(dt, &around, world.melt);
        // What lies is drawn again when it has changed enough to show
        let look = self.scene.look();
        if look != self.look {
            self.look = look;
            self.urgent = true;
        }
        self.since += dt;
        let due = if self.trod { 0.25 } else if world.falling.is_some() { 0.5 } else { 2.0 };
        if self.urgent || (self.stirred && self.since >= due) {
            self.version += 1;
            let version = self.version;
            for p in std::iter::once(&mut self.ground).chain(self.ledges.iter_mut()) {
                p.rests.retain(|r| r.gone.is_none_or(|g| g > version));
            }
            self.since = 0.0;
            self.stirred = false;
            self.urgent = false;
            self.trod = false;
        }
    }

    fn around(&self, world: &World) -> Around {
        let drift = self.ground.height(season::TREE_X);
        let lantern_drift = season::LANTERNS.map(|(at, _)| self.ground.height(world.size.0 * at));
        Around { size: world.size, floor: world.floor, drift, lantern_drift, wind: self.wind, pointer: world.pointer, now: world.now }
    }

    /// New ones come in at the top, as many as the amount keeps in the air.
    fn fall(&mut self, dt: f32, world: &World, wind: f32) {
        let (w, h) = world.size;
        let Some((kind, strength)) = world.falling else {
            self.last = None;
            return;
        };
        let target = kind.crowd() * (world.amount * 2.0) * strength * (w * h / (1920.0 * 1080.0));
        let falling = self.motes.iter().filter(|m| m.what == What::Fall(kind)).count() as f32;
        // Where the wind blows them from: wider than the screen on its upwind side
        let spread = |c: &mut Chance| {
            let lean = (wind * h / 300.0).clamp(-w * 0.6, w * 0.6);
            -lean.max(0.0) + c.unit() * (w + lean.abs())
        };
        if self.last != Some(kind) {
            // A new kind: the air is already full of it, not filling from the top
            self.last = Some(kind);
            self.motes.retain(|m| !matches!(m.what, What::Fall(k) if k != kind));
            let n = (target * 0.85) as usize;
            for _ in 0..n {
                let x = spread(&mut self.chance);
                let y = self.chance.unit() * h - 20.0;
                let m = self.mote(kind, x, y);
                self.motes.push(m);
            }
            return;
        }
        // Each lives about as long as it takes to fall the screen
        let mean_speed = match kind {
            Kind::Snow => 42.0,
            Kind::Rain => 900.0,
            Kind::Leaves => 50.0,
            Kind::Petals => 36.0,
        };
        self.due += target * mean_speed / (h + 40.0) * dt;
        while self.due >= 1.0 {
            self.due -= 1.0;
            if falling > target * 1.15 {
                continue;
            }
            let x = spread(&mut self.chance);
            let y = -12.0 - self.chance.unit() * 20.0;
            let m = self.mote(kind, x, y);
            self.motes.push(m);
        }
    }

    /// Everything in the air moves on, and what reaches a pile lands.
    fn travel(&mut self, dt: f32, world: &World, wind: f32) {
        let (w, h) = world.size;
        let t = self.time;
        let mut landed: Vec<(usize, Option<usize>, f32, f32)> = Vec::new();
        let mut caught = 0;
        let walkers = &world.walkers;
        let mut hit: Vec<(usize, usize)> = Vec::new();
        for (index, m) in self.motes.iter_mut().enumerate() {
            if m.push != (0.0, 0.0) {
                m.x += m.push.0 * dt;
                m.y += m.push.1 * dt;
                let fade = (-3.0 * dt).exp();
                m.push = (m.push.0 * fade, m.push.1 * fade);
                if m.push.0.abs() + m.push.1.abs() < 2.0 {
                    m.push = (0.0, 0.0);
                }
            }
            let (x0, y0) = (m.x, m.y);
            match m.what {
                What::Fall(Kind::Snow) => {
                    let sway = (m.phase + t * (0.7 + m.depth * 0.5)).sin() * (8.0 + 10.0 * m.depth);
                    m.vx += (wind * (0.35 + 0.65 * m.depth) + sway - m.vx) * (dt * 2.0).min(1.0);
                    m.x += m.vx * dt;
                    m.y += m.vy * dt;
                }
                What::Fall(Kind::Rain) => {
                    m.vx = wind * 1.8;
                    m.x += m.vx * dt;
                    m.y += m.vy * dt;
                }
                What::Fall(kind @ (Kind::Leaves | Kind::Petals)) => {
                    // A pendulum's swing as it drifts down: fastest down at the bottom of it
                    let (reach, rate) = if kind == Kind::Leaves { (34.0, 1.4) } else { (20.0, 1.9) };
                    let swing = (m.phase + t * rate).sin();
                    let push = (m.phase + t * rate).cos() * reach * rate;
                    m.vx += (wind * 0.8 + push - m.vx) * (dt * 3.0).min(1.0);
                    m.x += m.vx * dt;
                    // Still rising a little when thrown up by a sweep
                    let down = m.vy * (0.45 + 0.75 * (1.0 - swing.abs()));
                    m.y += down * dt;
                    if m.vy < 30.0 {
                        m.vy += 90.0 * dt;
                    }
                    m.angle = m.phase * 0.5 + swing * 0.7 + m.spin * t * 0.3;
                    m.turn += dt * (1.2 + m.spin.abs());
                }
                What::Clump => {
                    m.vy += 620.0 * dt;
                    m.x += m.vx * dt;
                    m.y += m.vy * dt;
                }
                What::Ball => {
                    m.vy += 700.0 * dt;
                    m.x += m.vx * dt;
                    m.y += m.vy * dt;
                    m.angle += m.spin * dt;
                    // A pet in its way
                    if let Some(w) = walkers.iter().find(|w| (m.x - w.x).abs() < 20.0 * w.size && m.y > w.y - 42.0 * w.size && m.y < w.y + 2.0) {
                        hit.push((index, w.key));
                        continue;
                    }
                    // Off the sides: gone
                    if m.x < -40.0 || m.x > w + 40.0 {
                        m.life = -1.0;
                        continue;
                    }
                }
                What::Powder | What::Splash => {
                    let g = if m.what == What::Splash { 900.0 } else { 260.0 };
                    let drag = (1.0 - dt * if m.what == What::Splash { 0.5 } else { 2.2 }).max(0.0);
                    m.vx = m.vx * drag + wind * 0.4 * dt;
                    m.vy = m.vy * drag + g * dt;
                    m.x += m.vx * dt;
                    m.y += m.vy * dt;
                    m.life -= dt;
                    continue;
                }
            }
            // Snow the fir catches
            if m.what == What::Fall(Kind::Snow) && m.depth > 0.3 && self.scene.catches(m.x, m.y, world.floor) && (index as u32 + (t * 10.0) as u32).is_multiple_of(6) {
                m.life = -1.0;
                caught += 1;
                continue;
            }
            // Down onto a pile: the first edge crossed on the way. Far ones pass windows by.
            let near = m.depth > 0.3 || matches!(m.what, What::Clump | What::Ball);
            let crossed = |p: &Pile| {
                if !p.holds(m.x) {
                    return false;
                }
                let top = p.y - p.height(m.x);
                y0 <= top && m.y >= top
            };
            if near && let Some(i) = self.ledges.iter().position(crossed) {
                landed.push((index, Some(i), m.x, m.y));
            } else if m.y >= self.ground.y - self.ground.height(m.x.clamp(0.0, w - 1.0)) && y0 < self.ground.y + 2.0 && m.x >= 0.0 && m.x < w {
                landed.push((index, None, m.x, m.y));
            }
            let _ = x0;
        }
        for _ in 0..caught {
            self.scene.caught();
        }
        // A snowball that hit a pet bursts on it (it can't land as well)
        landed.retain(|l| !hit.iter().any(|h| h.0 == l.0));
        // (Taken out from the end, so the places of those still to come don't change)
        enum Ends {
            Lands(Option<usize>, f32),
            Hits(usize),
        }
        let mut order: Vec<(usize, Ends)> = landed.iter().map(|&(i, pile, x, _)| (i, Ends::Lands(pile, x))).chain(hit.iter().map(|&(i, key)| (i, Ends::Hits(key)))).collect();
        order.sort_by_key(|o| std::cmp::Reverse(o.0));
        for (index, end) in order {
            let m = self.motes.swap_remove(index);
            match end {
                Ends::Lands(pile, x) => self.land(m, pile, x, world),
                Ends::Hits(key) => {
                    self.burst(m.x, m.y, 12, 1.0);
                    self.hits.push(key);
                }
            }
        }
        self.motes.retain(|m| m.life >= 0.0 && m.y < h + 60.0 && m.x > -w * 0.7 - 60.0 && m.x < w * 1.7 + 60.0 && !(matches!(m.what, What::Powder | What::Splash) && m.life <= 0.0));
    }

    fn pile_mut(&mut self, pile: Option<usize>) -> &mut Pile {
        match pile {
            Some(i) => &mut self.ledges[i],
            None => &mut self.ground,
        }
    }

    fn land(&mut self, m: Mote, pile: Option<usize>, x: f32, world: &World) {
        if m.what != What::Fall(Kind::Rain) && world.settle {
            self.stirred = true;
        }
        let ledge = pile.is_some();
        let cap = if ledge { 12.0 } else if world.melt { 34.0 } else { 64.0 };
        match m.what {
            What::Fall(Kind::Snow) => {
                if world.settle {
                    let amount = m.size * 1.5;
                    self.pile_mut(pile).add(x, amount, cap);
                }
            }
            What::Fall(Kind::Rain) => {
                let top = {
                    let p = self.pile_mut(pile);
                    p.y - p.height(x)
                };
                let n = 1 + self.chance.below(3) as usize;
                for _ in 0..n {
                    let (vx, vy) = ((self.chance.unit() - 0.5) * 120.0 + m.vx * 0.1, -(60.0 + self.chance.unit() * 110.0) * (0.5 + m.depth * 0.5));
                    self.motes.push(Mote { what: What::Splash, x, y: top - 1.0, vx, vy, size: 0.8 + m.depth * 0.5, depth: m.depth, phase: 0.0, angle: 0.0, spin: 0.0, turn: 0.0, hue: 0, life: 0.35 + self.chance.unit() * 0.2, push: (0.0, 0.0) });
                }
            }
            What::Fall(kind) => {
                if !world.settle {
                    return;
                }
                let most = if ledge { 36 } else { 420 };
                let lasts = 240.0 + self.chance.unit() * 300.0;
                let angle = (self.chance.unit() - 0.5) * 0.9 + if self.chance.unit() < 0.5 { 0.0 } else { std::f32::consts::PI };
                let face = 0.55 + 0.45 * self.chance.unit();
                let from = self.version + 1;
                let p = self.pile_mut(pile);
                let under = p.height(x);
                let thick = if kind == Kind::Leaves { 1.3 } else { 0.7 };
                p.rests.push(Rest { kind, x, lift: under + m.size * 0.18 * face, angle, face, size: m.size, hue: m.hue, age: 0.0, lasts, from, gone: None });
                p.add(x, thick * 2.0, cap);
                // Too many: the oldest goes
                if p.rests.iter().filter(|r| r.gone.is_none()).count() > most
                    && let Some(old) = p.rests.iter_mut().find(|r| r.gone.is_none())
                {
                    // Taken away with the next drawing of what lies, not before it
                    old.gone = Some(from);
                    let (x, thick) = (old.x, if old.kind == Kind::Leaves { 1.3 } else { 0.7 });
                    p.add(x, -thick * 2.0, cap);
                }
            }
            What::Clump | What::Ball => {
                let ball = m.what == What::Ball;
                if world.settle {
                    self.pile_mut(pile).add(x, m.size * if ball { 3.0 } else { 2.2 }, cap);
                }
                if ball {
                    self.urgent = true;
                }
                let top = {
                    let p = self.pile_mut(pile);
                    p.y - p.height(x)
                };
                let n = if ball { 16 } else { 5 + self.chance.below(6) as usize };
                self.burst(x, top - 1.0, n, if ball { 1.4 } else { 1.0 });
            }
            What::Powder | What::Splash => {}
        }
    }

    /// What lies settles, melts and withers.
    fn lie(&mut self, dt: f32, world: &World) {
        let melt = world.melt;
        // Melting, or leaves drying where they lie
        if (melt && std::iter::once(&self.ground).chain(&self.ledges).any(|p| p.cols.iter().any(|&h| h > 0.0))) || std::iter::once(&self.ground).chain(&self.ledges).any(|p| !p.rests.is_empty()) {
            self.stirred = true;
        }
        let ground = &mut self.ground;
        ground.slump(false);
        for pile in &mut self.ledges {
            pile.slump(true);
        }
        let thaw = |p: &mut Pile, base: f32, share: f32| {
            for h in &mut p.cols {
                if *h > 0.0 {
                    *h = (*h - dt * (base + *h * share)).max(0.0);
                }
            }
        };
        let snowing = world.falling.is_some_and(|(k, _)| k == Kind::Snow);
        if melt {
            // Slower while it snows, so the drift can build to its depth
            let (base, share) = if snowing { (0.003, 0.0009) } else { (0.012, 0.004) };
            thaw(&mut self.ground, base, share);
            for pile in &mut self.ledges {
                thaw(pile, base * 2.0, share * 2.5);
            }
        }
        let wither = |p: &mut Pile| {
            for r in &mut p.rests {
                r.age += dt;
            }
            if melt {
                let gone: Vec<(f32, f32)> = p.rests.iter().filter(|r| r.age > r.lasts + 20.0).map(|r| (r.x, if r.kind == Kind::Leaves { 1.3 } else { 0.7 })).collect();
                p.rests.retain(|r| r.age <= r.lasts + 20.0);
                for (x, thick) in gone {
                    p.add(x, -thick * 2.0, 64.0);
                }
            }
        };
        wither(&mut self.ground);
        for pile in &mut self.ledges {
            wither(pile);
        }
        for p in std::iter::once(&mut self.ground).chain(self.ledges.iter_mut()) {
            for h in &mut p.cols {
                *h = h.max(0.0);
            }
        }
    }

    /// A burst of powder at (x, y): `n` grains, flung `strength` times as far as a lump's.
    fn burst(&mut self, x: f32, y: f32, n: usize, strength: f32) {
        for _ in 0..n {
            let (vx, vy) = ((self.chance.unit() - 0.5) * 160.0 * strength, -(40.0 + self.chance.unit() * 120.0) * strength);
            self.motes.push(Mote { what: What::Powder, x, y, vx, vy, size: 0.8 + self.chance.unit() * 1.2, depth: 1.0, phase: 0.0, angle: 0.0, spin: 0.0, turn: 0.0, hue: 0, life: 0.5 + self.chance.unit() * 0.6, push: (0.0, 0.0) });
        }
    }

    /// The pointer moving through the air pushes what falls near it along with it, a little
    /// aside too, the way a hand through snowfall does.
    fn wake(&mut self, p: (f32, f32), v: (f32, f32), dt: f32) {
        let reach = 90.0;
        let speed = v.0.hypot(v.1);
        if speed < 40.0 {
            return;
        }
        for m in &mut self.motes {
            if !matches!(m.what, What::Fall(_) | What::Powder) {
                continue;
            }
            let (dx, dy) = (m.x - p.0, m.y - p.1);
            let d = dx.hypot(dy);
            if d > reach {
                continue;
            }
            // Rain is too heavy to move much; a leaf goes with it
            let give = match m.what {
                What::Fall(Kind::Rain) => 0.08,
                What::Fall(Kind::Leaves) => 0.7,
                _ => 0.5,
            };
            let k = (1.0 - d / reach) * give * (dt * 30.0).min(1.5) * (0.4 + 0.6 * m.depth);
            let out = 0.25 * speed / d.max(6.0);
            m.push.0 = (m.push.0 + (v.0 * 0.35 + dx * out) * k).clamp(-700.0, 700.0);
            m.push.1 = (m.push.1 + (v.1 * 0.35 + dy * out) * k).clamp(-700.0, 700.0);
        }
    }

    /// A click on the wallpaper: a puff of air from there, blowing what falls away and throwing
    /// up what lies under it.
    pub fn puff(&mut self, x: f32, y: f32) {
        let reach = 200.0;
        for m in &mut self.motes {
            let (dx, dy) = (m.x - x, m.y - y);
            let d = dx.hypot(dy);
            if d > reach || m.what == What::Ball {
                continue;
            }
            let k = (1.0 - d / reach).powf(0.7) * 520.0 / d.max(8.0);
            m.push.0 = (m.push.0 + dx * k).clamp(-900.0, 900.0);
            m.push.1 = (m.push.1 + dy * k).clamp(-900.0, 900.0);
        }
        // Close above a drift or a heap, it's blown up into the air
        let near = std::iter::once(&self.ground).chain(self.ledges.iter()).any(|p| x > p.x && x < p.x + p.w && (p.y - p.height(x) - y) < 70.0 && y < p.y + 8.0);
        if near {
            let at = |p: &Pile| p.y - p.height(x.clamp(p.x, p.x + p.w - 0.1));
            let ground = std::iter::once(&self.ground).chain(self.ledges.iter()).filter(|p| x > p.x && x < p.x + p.w && y < p.y + 8.0).map(at).min_by(|a, b| (a - y).abs().total_cmp(&(b - y).abs()));
            if let Some(top) = ground {
                for side in [-1.0, 1.0] {
                    self.sweep((x + side * 10.0, top), (side * 420.0, -300.0));
                }
                self.urgent = true;
            }
        }
    }

    /// A drag on the wallpaper let go: thrown from (x, y) at `v`, a snowball (with snow about),
    /// a handful of leaves or petals, or (in the rain, or nothing falling) only a puff.
    pub fn throw(&mut self, x: f32, y: f32, v: (f32, f32), kind: Option<Kind>) {
        let v = (v.0.clamp(-2400.0, 2400.0), v.1.clamp(-2400.0, 2400.0));
        let snowy = kind == Some(Kind::Snow) || self.ground.cols.iter().any(|&h| h > 3.0);
        match kind {
            Some(k @ (Kind::Leaves | Kind::Petals)) => {
                for _ in 0..9 {
                    let (ox, oy) = ((self.chance.unit() - 0.5) * 14.0, (self.chance.unit() - 0.5) * 14.0);
                    let mut m = self.mote(k, x + ox, y + oy);
                    m.depth = 1.0;
                    m.push = (v.0 * (0.4 + 0.4 * self.chance.unit()), v.1 * (0.4 + 0.4 * self.chance.unit()) - 120.0);
                    self.motes.push(m);
                }
            }
            _ if snowy => {
                let spin = (self.chance.unit() - 0.5) * 12.0;
                self.motes.push(Mote { what: What::Ball, x, y, vx: v.0, vy: v.1, size: 7.5, depth: 1.0, phase: 0.0, angle: 0.0, spin, turn: 0.0, hue: 0, life: 10.0, push: (0.0, 0.0) });
            }
            _ => self.puff(x, y),
        }
    }

    /// Pets walking through what lies: snow pressed down under their feet and pushed aside,
    /// powder kicked up running; leaves rustled up now and then.
    fn trample(&mut self, dt: f32, world: &World) {
        for w in &world.walkers {
            let pile = &mut self.ground;
            if w.x < pile.x || w.x >= pile.x + pile.w {
                continue;
            }
            let top = pile.y - pile.height(w.x);
            // In it or on it, not up in the air
            if w.y < top - 6.0 {
                continue;
            }
            let speed = w.vx.abs();
            if speed < 6.0 {
                continue;
            }
            let reach = 11.0 * w.size;
            let press = (dt * speed * 0.05).min(0.6);
            let mut moved = 0.0;
            for (i, h) in pile.cols.iter_mut().enumerate() {
                let x = pile.x + i as f32 * STEP;
                let d = (x - w.x).abs();
                // Pressed down to about a third: the tracks of something that walked through
                if d < reach && *h > 1.0 {
                    let take = (*h * press * (1.0 - d / reach)).min(*h - 1.0);
                    *h -= take;
                    moved += take;
                }
            }
            if moved > 0.0 {
                let side = w.vx.signum();
                pile.add(w.x - side * (reach + 3.0), moved * 0.3, 64.0);
                pile.add(w.x + side * (reach + 3.0), moved * 0.3, 64.0);
                self.stirred = true;
                self.trod = true;
            }
            // Running: snow kicked up behind, leaves sent flying
            if speed > 100.0 && self.chance.unit() < dt * 12.0 {
                let behind = w.x - w.vx.signum() * 12.0 * w.size;
                let deep = self.ground.height(behind) > 2.0;
                if deep {
                    let y = self.ground.y - self.ground.height(behind);
                    for _ in 0..3 {
                        let (vx, vy) = (-w.vx * (0.2 + 0.3 * self.chance.unit()), -(60.0 + self.chance.unit() * 110.0));
                        self.motes.push(Mote { what: What::Powder, x: behind, y, vx, vy, size: 0.8 + self.chance.unit() * 1.2, depth: 1.0, phase: 0.0, angle: 0.0, spin: 0.0, turn: 0.0, hue: 0, life: 0.5 + self.chance.unit() * 0.5, push: (0.0, 0.0) });
                    }
                }
                if self.ground.rests.iter().any(|r| (r.x - behind).abs() < 14.0) && self.chance.unit() < 0.5 {
                    let y = self.ground.y - self.ground.height(behind);
                    self.sweep((behind, y), (-w.vx * 0.6, -200.0));
                    self.urgent = true;
                }
            }
        }
    }

    /// How deep what lies on the ground is at x (a pet stands on it).
    pub fn ground_at(&self, x: f32) -> f32 {
        if x < self.ground.x || x >= self.ground.x + self.ground.w {
            return 0.0;
        }
        self.ground.height(x)
    }

    /// Something falling low enough near x for a pet standing at `floor` to leap at: a leaf, a
    /// petal, a big near flake; the nearest.
    pub fn prey(&self, x: f32, floor: f32, reach: f32) -> Option<(f32, f32)> {
        self.motes
            .iter()
            .filter(|m| match m.what {
                What::Fall(Kind::Leaves | Kind::Petals) => true,
                What::Fall(Kind::Snow) => m.depth > 0.7,
                _ => false,
            })
            .filter(|m| (m.x - x).abs() < reach && m.y > floor - 75.0 && m.y < floor - 12.0)
            .min_by(|a, b| (a.x - x).abs().total_cmp(&(b.x - x).abs()))
            .map(|m| (m.x, m.y))
    }

    /// A pet's snap at (x, y): what falls there is caught (gone). Says whether it got one.
    pub fn catch(&mut self, x: f32, y: f32) -> bool {
        let near = self.motes.iter().enumerate().filter(|(_, m)| matches!(m.what, What::Fall(k) if k != Kind::Rain)).map(|(i, m)| (i, (m.x - x).hypot(m.y - y))).filter(|(_, d)| *d < 26.0).min_by(|a, b| a.1.total_cmp(&b.1));
        match near {
            Some((i, _)) => {
                self.motes.swap_remove(i);
                true
            }
            None => false,
        }
    }

    /// A pet shaking itself off at (x, y): snow as powder, rain as drops (`amount` 0 to 1).
    pub fn spray(&mut self, x: f32, y: f32, water: bool, amount: f32) {
        let n = (6.0 + 22.0 * amount.clamp(0.0, 1.0)) as usize;
        for _ in 0..n {
            let a = self.chance.unit() * std::f32::consts::PI;
            let speed = 70.0 + self.chance.unit() * 140.0;
            let (vx, vy) = (a.cos() * speed, -a.sin() * speed * 0.8);
            let (what, life, size) = if water { (What::Splash, 0.4 + self.chance.unit() * 0.25, 1.0) } else { (What::Powder, 0.6 + self.chance.unit() * 0.6, 0.9 + self.chance.unit() * 1.1) };
            self.motes.push(Mote { what, x: x + (self.chance.unit() - 0.5) * 24.0, y: y + (self.chance.unit() - 0.5) * 10.0, vx, vy, size, depth: 1.0, phase: 0.0, angle: 0.0, spin: 0.0, turn: 0.0, hue: 0, life, push: (0.0, 0.0) });
        }
    }

    /// The pets snowballs have hit since last asked.
    pub fn take_hits(&mut self) -> Vec<usize> {
        std::mem::take(&mut self.hits)
    }

    /// The pointer moving through a pile throws it up and aside; says whether anything moved.
    fn sweep(&mut self, p: (f32, f32), v: (f32, f32)) -> bool {
        let reach = 20.0;
        let mut thrown: Vec<(f32, f32, f32)> = Vec::new();
        let mut loose: Vec<Rest> = Vec::new();
        let mut piles: Vec<&mut Pile> = std::iter::once(&mut self.ground).chain(self.ledges.iter_mut()).collect();
        for pile in piles.iter_mut() {
            if !(p.0 > pile.x - reach && p.0 < pile.x + pile.w + reach) {
                continue;
            }
            let surface = pile.y - pile.height(p.0.clamp(pile.x, pile.x + pile.w - 0.1));
            if p.1 < surface - 10.0 || p.1 > pile.y + 6.0 {
                continue;
            }
            let side = if v.0 >= 0.0 { 1.0 } else { -1.0 };
            let mut moved = 0.0;
            for (i, h) in pile.cols.iter_mut().enumerate() {
                let x = pile.x + i as f32 * STEP;
                let d = (x - p.0).abs();
                if d > reach || *h < 0.3 {
                    continue;
                }
                let take = *h * 0.55 * (1.0 - d / reach);
                *h -= take;
                moved += take;
                thrown.push((x, pile.y - *h, take));
            }
            // Some of it is pushed along, piling up beside the sweep
            if moved > 0.0 {
                let to = p.0 + side * (reach + 4.0);
                let cap = 64.0;
                pile.add(to, moved * 0.35, cap);
                pile.add(to + side * STEP * 2.0, moved * 0.2, cap);
            }
            let (keep, go): (Vec<Rest>, Vec<Rest>) = pile.rests.drain(..).partition(|r| (r.x - p.0).abs() > reach);
            pile.rests = keep;
            for r in &go {
                let thick = if r.kind == Kind::Leaves { 1.3 } else { 0.7 };
                pile.add(r.x, -thick * 2.0, 64.0);
            }
            loose.extend(go.into_iter().map(|mut r| {
                r.lift = pile.y - r.lift;
                r
            }));
        }
        let moved_any = !thrown.is_empty() || !loose.is_empty();
        let budget = 40;
        let total: f32 = thrown.iter().map(|t| t.2).sum();
        if total > 0.0 {
            for (x, y, take) in thrown {
                let n = ((take / total) * budget as f32).ceil().min(6.0) as usize;
                for _ in 0..n {
                    let vx = v.0 * (0.15 + 0.25 * self.chance.unit()) + (self.chance.unit() - 0.5) * 90.0;
                    let vy = -(50.0 + self.chance.unit() * 160.0) + v.1.min(0.0) * 0.2;
                    self.motes.push(Mote { what: What::Powder, x, y, vx, vy, size: 0.8 + self.chance.unit() * 1.3, depth: 1.0, phase: 0.0, angle: 0.0, spin: 0.0, turn: 0.0, hue: 0, life: 0.6 + self.chance.unit() * 0.7, push: (0.0, 0.0) });
                }
            }
        }
        for r in loose {
            let mut m = self.mote(r.kind, r.x, r.lift);
            m.hue = r.hue;
            m.depth = 1.0;
            m.size = r.size;
            m.vx = v.0 * 0.3;
            m.vy = -(60.0 + self.chance.unit() * 120.0);
            self.motes.push(m);
        }
        moved_any
    }

    /// Paints the frame whole (a snapshot's).
    pub fn draw(&self, c: &mut Canvas, world: &World) {
        self.draw_still(c, world);
        self.draw_moving(c, world);
    }

    /// What lies: the drifts and heaps, and the season's scene standing in them.
    fn draw_still(&self, c: &mut Canvas, world: &World) {
        for pile in std::iter::once(&self.ground).chain(self.ledges.iter()) {
            draw_pile(c, pile, self.version, true);
        }
        self.scene.draw_ground(c, &self.around(world), false);
    }

    /// What moves: fireworks far off, everything in the air, the lights, ghosts.
    fn draw_moving(&self, c: &mut Canvas, world: &World) {
        let around = self.around(world);
        self.scene.draw_back(c);
        for pile in std::iter::once(&self.ground).chain(self.ledges.iter()) {
            draw_pile(c, pile, self.version, false);
        }
        for m in &self.motes {
            draw_mote(c, m, self.time);
        }
        self.scene.draw_ground(c, &around, true);
        self.scene.draw_front(c, &around);
    }

    /// Where the still parts are, in boxes of logical pixels: the band along the ground (taller
    /// with the season's scene in it), and one over each ledge something lies on.
    fn still_areas(&self, world: &World) -> Vec<(f32, f32, f32, f32)> {
        let deepest = |p: &Pile| p.cols.iter().copied().fold(0.0, f32::max) + if p.rests.is_empty() { 0.0 } else { 14.0 };
        let mut areas = Vec::new();
        let scene = match self.scene.season {
            Some(Season::NewYear) => season::TREE_H + 24.0 + self.ground.height(season::TREE_X),
            Some(Season::Halloween) => 56.0 + self.ground.cols.iter().copied().fold(0.0, f32::max),
            None => 0.0,
        };
        let tall = (deepest(&self.ground) + 4.0).max(scene);
        if tall > 4.5 {
            areas.push((0.0, world.floor - tall, world.size.0, tall + 2.0));
        }
        for p in &self.ledges {
            let tall = deepest(p);
            if tall > 0.1 {
                // (a leaf lying on the edge can hang a little over it)
                areas.push((p.x - 8.0, p.y - tall - 6.0, p.w + 16.0, tall + 16.0));
            }
        }
        areas
    }

    /// Paints a frame into a buffer that holds `held` (and changes it to what it holds now),
    /// while the compositor shows `shown`: what lies is drawn again only when it has changed,
    /// what moves every time, over it. Says which tiles have changed since what's shown.
    #[allow(clippy::too_many_arguments)]
    pub fn paint(&self, px: &mut [u8], size: (i32, i32), scale: f32, opacity: f32, world: &World, kept: &mut Kept, held: &mut Held, shown: &mut Held) -> Tiles {
        if kept.version != self.version || kept.size != size || kept.scale != scale || kept.opacity != opacity {
            kept.version = self.version;
            kept.size = size;
            kept.scale = scale;
            kept.opacity = opacity;
            kept.bands.clear();
            kept.tiles = Tiles::new(size.0, size.1);
            for (x, y, w, h) in self.still_areas(world) {
                let Some(mut band) = Band::new(x, y, w, h, scale, size) else { continue };
                let mut c = Canvas::band(&mut band, size, scale);
                c.opacity = opacity;
                self.draw_still(&mut c, world);
                kept.tiles = kept.tiles.union(&c.tiles);
                kept.bands.push(band);
            }
            // (A new version of the same pixels: always drawn again, even if nothing showed)
            kept.version = self.version;
        }
        let mut c = Canvas::new(px, size.0, size.1, scale);
        c.opacity = opacity;
        if held.version != kept.version || held.still.on.len() != c.tiles.on.len() {
            c.clear(&held.moving.union(&held.still));
            c.blit(&kept.bands);
            held.still = kept.tiles.clone();
            held.version = kept.version;
        } else {
            c.restore(&held.moving, &kept.bands);
        }
        self.draw_moving(&mut c, world);
        let moving = c.tiles;
        let mut changed = moving.union(&shown.moving);
        if shown.version != kept.version || shown.still.on.len() != moving.on.len() {
            changed = changed.union(&shown.still).union(&kept.tiles);
            shown.still = kept.tiles.clone();
            shown.version = kept.version;
        }
        held.moving = moving.clone();
        shown.moving = moving;
        changed
    }

    #[cfg(test)]
    fn lying(&self) -> f32 {
        self.ground.snow() + self.ledges.iter().map(Pile::snow).sum::<f32>()
    }
}

fn leaf_ink(kind: Kind, hue: u8, age: f32, lasts: f32) -> (Ink, Ink) {
    match kind {
        Kind::Leaves => {
            let ink = LEAVES[hue as usize % LEAVES.len()];
            let dry = ((age - lasts * 0.6) / (lasts * 0.4)).clamp(0.0, 1.0);
            let ink = ink.mix(WILTED, dry * 0.5);
            (ink, ink.darker(0.28))
        }
        _ => {
            let ink = PETALS[hue as usize % PETALS.len()];
            // Petals brown from their edges as they wilt: the whole petal, here, a little
            let wilt = ((age - lasts * 0.4) / (lasts * 0.6)).clamp(0.0, 1.0);
            let ink = ink.mix(WILTED, wilt * 0.7);
            (ink, ink)
        }
    }
}

fn draw_mote(c: &mut Canvas, m: &Mote, time: f32) {
    match m.what {
        What::Fall(Kind::Snow) => {
            let alpha = 0.42 + 0.58 * m.depth;
            c.dot(m.x, m.y, m.size, FLAKE.alpha(alpha), 0.75);
        }
        What::Fall(Kind::Rain) => {
            let len = m.vy * (0.022 + 0.014 * m.depth);
            let tail = (m.x - m.vx / m.vy * len, m.y - len);
            c.line(tail, (m.x, m.y), m.size, RAIN.alpha(0.36 + 0.44 * m.depth), true);
        }
        What::Fall(kind) => {
            let (ink, vein) = leaf_ink(kind, m.hue, 0.0, 1.0);
            let face = m.turn.cos();
            // The underside, seen as it tumbles, is paler
            let ink = if face < 0.0 { ink.lighter(0.18) } else { ink };
            let alpha = 0.55 + 0.45 * m.depth;
            let glint = if kind == Kind::Petals { ((m.turn * 2.0 + time).sin().max(0.0)).powi(6) * 0.25 } else { 0.0 };
            let (len, wide) = if kind == Kind::Leaves { (m.size, m.size * 0.55) } else { (m.size, m.size * 0.72) };
            c.blade(m.x, m.y, len, wide, m.angle, face, ink.lighter(glint).alpha(alpha), (kind == Kind::Leaves).then_some(vein.alpha(alpha)), kind == Kind::Petals);
            if kind == Kind::Leaves {
                let (s, co) = m.angle.sin_cos();
                let stalk = (m.x - co * len * 0.5, m.y - s * len * 0.5);
                c.line(stalk, (stalk.0 - co * 3.0, stalk.1 - s * 3.0), 0.9, vein.alpha(alpha), false);
            }
        }
        What::Clump => {
            c.dot(m.x, m.y, m.size, DRIFT, 0.35);
            c.dot(m.x - m.size * 0.3, m.y - m.size * 0.3, m.size * 0.5, WHITE, 0.6);
        }
        What::Powder => {
            let k = (m.life / 0.8).clamp(0.0, 1.0);
            c.dot(m.x, m.y, m.size, FLAKE.alpha(0.85 * k), 0.7);
        }
        What::Splash => {
            let k = (m.life / 0.4).clamp(0.0, 1.0);
            c.dot(m.x, m.y, m.size, RAIN.alpha(0.6 * k), 0.5);
        }
        What::Ball => {
            // A packed ball, shaded underneath, a glint turning with it, a faint streak behind
            let back = (m.x - m.vx * 0.035, m.y - m.vy * 0.035);
            c.line(back, (m.x, m.y), m.size * 1.4, FLAKE.alpha(0.22), true);
            c.dot(m.x, m.y + 0.6, m.size + 0.6, DRIFT.darker(0.25).alpha(0.7), 0.6);
            c.dot(m.x, m.y, m.size, DRIFT, 0.4);
            let (s, co) = m.angle.sin_cos();
            c.dot(m.x + co * m.size * 0.4 - 1.0, m.y + s * m.size * 0.3 - 1.4, m.size * 0.45, WHITE, 0.6);
        }
    }
}

/// A pile as it lies at `version` (`still`), or only what landed on it since (not `still`).
fn draw_pile(c: &mut Canvas, pile: &Pile, version: u64, still: bool) {
    // Snow lies as a drift; a heap of leaves only under its leaves
    if still && pile.rests.is_empty() {
        c.drift(pile.x, STEP, &pile.cols, pile.y, DRIFT, WHITE);
    }
    for r in pile.rests.iter().filter(|r| (r.from <= version) == still && r.gone.is_none_or(|g| g > version)) {
        let (ink, vein) = leaf_ink(r.kind, r.hue, r.age, r.lasts);
        let fade = 1.0 - ((r.age - r.lasts) / 20.0).clamp(0.0, 1.0);
        let (len, wide) = if r.kind == Kind::Leaves { (r.size, r.size * 0.55) } else { (r.size, r.size * 0.72) };
        c.blade(r.x, pile.y - r.lift, len, wide, r.angle, r.face, ink.alpha(fade), (r.kind == Kind::Leaves).then_some(vein.alpha(fade)), r.kind == Kind::Petals);
    }
}

/// A sky stepped on for a while, for a snapshot: what falls in a screen of this size after
/// `seconds`, with the season given and a dock-sized ledge in the middle.
pub fn preview(kind: Option<Kind>, season: Option<Season>, seconds: f32, size: (f32, f32), floor: f32, now: chrono::NaiveDateTime) -> (Sky, World) {
    let mut sky = Sky::new(Chance::new(11));
    let ledge = Ledge { key: 7, x: size.0 * 0.38, y: size.1 * 0.42, w: size.0 * 0.24 };
    let world = |pointer| World { size, floor, ledges: vec![ledge], falling: kind.map(|k| (k, 1.0)), amount: 0.5, wind: None, pointer, settle: true, melt: true, season, now, walkers: Vec::new() };
    let frames = (seconds * 15.0) as usize;
    let fast = World { amount: 1.0, ..world(None) };
    for f in 0..frames {
        // Most of the time sped through at a heavier fall, so the drifts have built up
        let w = if f + 45 < frames { &fast } else { &world(None) };
        sky.set_ledges(&w.ledges, false);
        sky.step(1.0 / 15.0, w);
    }
    let shown = world(None);
    (sky, shown)
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;

    fn now() -> chrono::NaiveDateTime {
        NaiveDate::from_ymd_opt(2026, 6, 1).unwrap().and_hms_opt(12, 0, 0).unwrap()
    }

    fn world(kind: Option<Kind>, ledges: Vec<Ledge>) -> World {
        World { size: (800.0, 600.0), floor: 600.0, ledges, falling: kind.map(|k| (k, 1.0)), amount: 0.5, wind: Some(0.0), pointer: None, settle: true, melt: false, season: None, now: now(), walkers: Vec::new() }
    }

    fn run(sky: &mut Sky, w: &World, seconds: f32) {
        for _ in 0..(seconds * 30.0) as usize {
            sky.set_ledges(&w.ledges, false);
            sky.step(1.0 / 30.0, w);
        }
    }

    #[test]
    fn the_weather_says_what_falls() {
        let mut weather = crate::weather::Weather { available: true, code: 73, ..Default::default() };
        assert_eq!(falling("weather", &weather), Some((Kind::Snow, 1.0)));
        weather.code = 65;
        assert_eq!(falling("weather", &weather).map(|f| f.0), Some(Kind::Rain));
        weather.code = 0;
        assert_eq!(falling("weather", &weather), None, "nothing while it's clear");
        weather.available = false;
        weather.code = 73;
        assert_eq!(falling("weather", &weather), None, "nor when the weather isn't known");
        assert_eq!(falling("leaves", &weather), Some((Kind::Leaves, 1.0)));
        assert_eq!(falling("off", &weather), None);
        assert!(from_code(75).unwrap().1 > from_code(71).unwrap().1, "heavy snow is more");
    }

    #[test]
    fn snow_fills_the_air_and_piles_up_on_the_ground_and_ledges() {
        let mut sky = Sky::new(Chance::new(1));
        let ledge = Ledge { key: 9, x: 200.0, y: 300.0, w: 300.0 };
        let w = world(Some(Kind::Snow), vec![ledge]);
        run(&mut sky, &w, 1.0);
        let crowd = sky.motes.len();
        assert!(crowd > 30, "the air starts full: {crowd}");
        run(&mut sky, &w, 120.0);
        assert!(sky.ground.snow() > 100.0, "a drift along the foot: {}", sky.ground.snow());
        assert!(sky.ledges[0].snow() > 10.0, "and on the window: {}", sky.ledges[0].snow());
        // No steeper than it holds
        for p in std::iter::once(&sky.ground).chain(&sky.ledges) {
            for pair in p.cols.windows(2) {
                assert!((pair[0] - pair[1]).abs() < 4.0, "{pair:?}");
            }
        }
        let ends = &sky.ledges[0].cols;
        assert!(ends[0] <= 1.01 && ends[ends.len() - 1] <= 1.01, "it runs off a window's ends");
    }

    #[test]
    fn melting_keeps_the_drift_low_and_takes_it_away_once_it_stops() {
        let mut sky = Sky::new(Chance::new(2));
        let mut w = world(Some(Kind::Snow), vec![]);
        w.melt = true;
        w.amount = 1.0;
        run(&mut sky, &w, 300.0);
        let deepest = sky.ground.cols.iter().copied().fold(0.0, f32::max);
        assert!(deepest > 3.0 && deepest <= 34.0, "{deepest}");
        w.falling = None;
        run(&mut sky, &w, 1200.0);
        assert!(sky.ground.snow() < 1.0, "gone once it stopped: {}", sky.ground.snow());
        assert!(!sky.busy() && sky.delay(1.0 / 30.0).is_none(), "nothing more to draw");
    }

    #[test]
    fn a_window_that_moves_sheds_its_snow() {
        let mut sky = Sky::new(Chance::new(3));
        let ledge = Ledge { key: 9, x: 200.0, y: 300.0, w: 300.0 };
        let mut w = world(Some(Kind::Snow), vec![ledge]);
        run(&mut sky, &w, 90.0);
        let before = sky.ledges[0].snow();
        assert!(before > 10.0);
        w.ledges[0].x += 40.0;
        w.falling = None;
        sky.set_ledges(&w.ledges, false);
        assert!(sky.ledges[0].snow() < 0.01, "the moved window starts bare");
        assert!(sky.motes.iter().any(|m| m.what == What::Clump), "its snow falls in lumps");
        let ground = sky.ground.snow();
        run(&mut sky, &w, 3.0);
        assert!(sky.ground.snow() > ground, "and lands below");
        assert!(!sky.motes.iter().any(|m| m.what == What::Clump), "bursting where it lands");
        // Another workspace: its windows go without shedding
        run(&mut sky, &World { falling: Some((Kind::Snow, 1.0)), ..world(Some(Kind::Snow), w.ledges.clone()) }, 60.0);
        sky.set_ledges(&[], true);
        assert!(!sky.motes.iter().any(|m| m.what == What::Clump));
    }

    #[test]
    fn rain_splashes_and_never_piles_up() {
        let mut sky = Sky::new(Chance::new(4));
        let w = world(Some(Kind::Rain), vec![Ledge { key: 1, x: 100.0, y: 200.0, w: 400.0 }]);
        run(&mut sky, &w, 20.0);
        assert!(sky.motes.iter().any(|m| m.what == What::Splash));
        assert!(sky.lying() < 0.01);
    }

    #[test]
    fn leaves_lie_in_heaps_and_the_pointer_scatters_them() {
        let mut sky = Sky::new(Chance::new(5));
        let mut w = world(Some(Kind::Leaves), vec![]);
        run(&mut sky, &w, 120.0);
        let lying = sky.ground.rests.len();
        assert!(lying > 10, "{lying}");
        // Sweep along the ground
        w.falling = None;
        let at = sky.ground.rests[0].x;
        w.pointer = Some((at - 40.0, 596.0));
        run(&mut sky, &w, 0.1);
        for k in 0..20 {
            w.pointer = Some((at - 40.0 + k as f32 * 5.0, 596.0));
            sky.step(1.0 / 30.0, &w);
        }
        assert!(sky.ground.rests.len() < lying, "some were thrown up");
        assert!(sky.motes.iter().any(|m| m.what == What::Fall(Kind::Leaves) && m.vy < 0.0 || m.y < 590.0));
    }

    #[test]
    fn the_pointer_sweeps_a_drift_aside() {
        let mut sky = Sky::new(Chance::new(6));
        let mut w = world(Some(Kind::Snow), vec![]);
        w.amount = 1.0;
        run(&mut sky, &w, 200.0);
        w.falling = None;
        let at = 400.0;
        let before = sky.ground.height(at);
        assert!(before > 2.0);
        for k in 0..12 {
            w.pointer = Some((at - 30.0 + k as f32 * 5.0, 598.0));
            sky.step(1.0 / 30.0, &w);
        }
        assert!(sky.ground.height(at) < before * 0.7, "{} → {}", before, sky.ground.height(at));
        assert!(sky.motes.iter().any(|m| m.what == What::Powder), "it sprays");
    }

    /// Two buffers taking turns, as with the compositor: frames painted from what was kept,
    /// with only the changed tiles copied to what's on screen. Returns, frame by frame, how far
    /// the screen differs from the frame drawn whole (the largest difference in any channel),
    /// and what painting took a frame, in milliseconds.
    fn play(kind: Kind, season: Option<Season>, frames: usize, size: (i32, i32), sweep: bool) -> (Vec<u8>, f64) {
        let (w, h) = (size.0 as f32, size.1 as f32);
        let (mut sky, mut world) = preview(Some(kind), season, 300.0, (w, h), h, now());
        let mut buffers = vec![(vec![0u8; (size.0 * size.1 * 4) as usize], Held::default()); 2];
        let mut screen = vec![0u8; (size.0 * size.1 * 4) as usize];
        let (mut kept, mut shown) = (Kept::default(), Held::default());
        let mut worst = Vec::new();
        let mut spent = 0.0;
        for f in 0..frames {
            if sweep {
                world.pointer = Some(((f as f32 * 9.0) % w, h - 3.0));
            }
            sky.step(1.0 / 30.0, &world);
            let (px, held) = &mut buffers[f % 2];
            let start = std::time::Instant::now();
            let changed = sky.paint(px, size, 1.0, 0.9, &world, &mut kept, held, &mut shown);
            spent += start.elapsed().as_secs_f64();
            // The compositor takes the changed tiles from this buffer
            for (x, y, rw, rh) in changed.rects(size.0, size.1) {
                for row in y..y + rh {
                    let i = ((row * size.0 + x) * 4) as usize;
                    let n = (rw * 4) as usize;
                    screen[i..i + n].copy_from_slice(&px[i..i + n]);
                }
            }
            let mut whole = vec![0u8; (size.0 * size.1 * 4) as usize];
            let mut c = Canvas::new(&mut whole, size.0, size.1, 1.0);
            c.opacity = 0.9;
            sky.draw(&mut c, &world);
worst.push(screen.iter().zip(&whole).map(|(a, b)| a.abs_diff(*b)).max().unwrap_or(0));
        }
        (worst, spent * 1000.0 / frames as f64)
    }

    #[test]
    fn the_pointer_pushes_what_falls_aside() {
        let w = World { amount: 2.0, ..world(Some(Kind::Snow), vec![]) };
        let mut sky = Sky::new(Chance::new(3));
        run(&mut sky, &w, 20.0);
        // Swept quickly left to right through the middle of the air
        let before: Vec<(f32, f32)> = sky.motes.iter().map(|m| (m.x, m.y)).collect();
        for f in 0..8 {
            let w = World { pointer: Some((200.0 + f as f32 * 50.0, 300.0)), amount: 2.0, ..world(Some(Kind::Snow), vec![]) };
            sky.step(1.0 / 30.0, &w);
        }
        let pushed = sky.motes.iter().filter(|m| m.push.0 > 40.0).count();
        assert!(pushed >= 5, "only {pushed} of {} pushed", before.len());
        // and left alone far from it
        assert!(sky.motes.iter().filter(|m| (m.y - 300.0).abs() > 200.0).all(|m| m.push == (0.0, 0.0)));
    }

    #[test]
    fn a_click_blows_it_about_and_a_drag_throws_a_snowball() {
        let w = world(Some(Kind::Snow), vec![]);
        let mut sky = Sky::new(Chance::new(4));
        run(&mut sky, &w, 60.0);
        // A puff: what's near is blown away from the click
        sky.puff(400.0, 300.0);
        let near: Vec<&Mote> = sky.motes.iter().filter(|m| matches!(m.what, What::Fall(_)) && (m.x - 400.0).hypot(m.y - 300.0) < 150.0).collect();
        assert!(!near.is_empty());
        assert!(near.iter().all(|m| (m.push.0 * (m.x - 400.0) + m.push.1 * (m.y - 300.0)) >= 0.0));
        // A snowball lobbed up and over lands, adds to the drift and bursts into powder
        let lying = sky.ground.snow();
        sky.throw(100.0, 400.0, (500.0, -300.0), Some(Kind::Snow));
        assert!(sky.motes.iter().any(|m| m.what == What::Ball));
        let mut burst = false;
        for _ in 0..90 {
            sky.step(1.0 / 30.0, &World { falling: None, ..world(Some(Kind::Snow), vec![]) });
            burst |= sky.motes.iter().any(|m| m.what == What::Powder);
        }
        assert!(burst && !sky.motes.iter().any(|m| m.what == What::Ball));
        assert!(sky.ground.snow() > lying);
        // Leaves: a handful thrown
        let mut sky = Sky::new(Chance::new(4));
        sky.step(0.03, &world(Some(Kind::Leaves), vec![]));
        let n = sky.motes.len();
        sky.throw(100.0, 400.0, (500.0, -300.0), Some(Kind::Leaves));
        assert_eq!(sky.motes.len(), n + 9);
    }

    #[test]
    fn a_snowball_hits_a_pet_in_its_way() {
        let mut sky = Sky::new(Chance::new(5));
        let walker = Walker { key: 3, x: 500.0, y: 600.0, vx: 0.0, size: 1.0 };
        let w = World { walkers: vec![walker], ..world(Some(Kind::Snow), vec![]) };
        sky.step(0.03, &w);
        sky.throw(200.0, 560.0, (900.0, -100.0), Some(Kind::Snow));
        let mut hits = Vec::new();
        for _ in 0..30 {
            sky.step(1.0 / 30.0, &w);
            hits.extend(sky.take_hits());
        }
        assert_eq!(hits, [3]);
    }

    #[test]
    fn a_pet_leaves_tracks_in_the_snow() {
        let mut sky = Sky::new(Chance::new(6));
        let w = world(Some(Kind::Snow), vec![]);
        run(&mut sky, &w, 240.0);
        let before = sky.ground_at(400.0);
        assert!(before > 4.0, "{before}");
        let lying = sky.ground.snow();
        for f in 0..60 {
            let walker = Walker { key: 0, x: 300.0 + f as f32 * 3.4, y: 600.0 - sky.ground_at(300.0 + f as f32 * 3.4), vx: 100.0, size: 1.0 };
            sky.step(1.0 / 30.0, &World { falling: None, walkers: vec![walker], ..world(Some(Kind::Snow), vec![]) });
        }
        assert!(sky.ground_at(400.0) < before * 0.8, "{} after {before}", sky.ground_at(400.0));
        // Pressed and pushed aside, not lost (beyond the little that melts or is kicked up)
        assert!(sky.ground.snow() > lying * 0.85);
    }

    #[test]
    fn pets_can_leap_at_what_falls_low_and_catch_it() {
        let mut sky = Sky::new(Chance::new(7));
        let w = world(Some(Kind::Leaves), vec![]);
        run(&mut sky, &w, 30.0);
        let mut found = None;
        for _ in 0..900 {
            sky.step(1.0 / 30.0, &w);
            found = (0..800).step_by(40).find_map(|x| sky.prey(x as f32, 600.0, 130.0));
            if found.is_some() {
                break;
            }
        }
        let (x, y) = found.expect("a leaf low somewhere");
        assert!(y > 600.0 - 75.0 && y < 600.0 - 12.0);
        let n = sky.motes.len();
        assert!(sky.catch(x + 5.0, y - 5.0));
        assert_eq!(sky.motes.len(), n - 1);
        assert!(!sky.catch(-500.0, -500.0));
    }

    #[test]
    fn a_storm_has_more_in_the_air() {
        let mut light = Sky::new(Chance::new(8));
        let mut storm = Sky::new(Chance::new(8));
        run(&mut light, &World { amount: 0.25, ..world(Some(Kind::Snow), vec![]) }, 20.0);
        run(&mut storm, &World { amount: 3.0, ..world(Some(Kind::Snow), vec![]) }, 20.0);
        assert!(storm.motes.len() > light.motes.len() * 6, "{} vs {}", storm.motes.len(), light.motes.len());
    }

    #[test]
    fn frames_painted_from_what_was_kept_are_the_whole_picture() {
        for (kind, season, sweep) in [(Kind::Snow, Some(Season::NewYear), true), (Kind::Leaves, Some(Season::Halloween), true), (Kind::Rain, None, false), (Kind::Petals, None, false)] {
            let (worst, _) = play(kind, season, 90, (640, 400), sweep);
            assert!(worst.iter().all(|&d| d <= 2), "{kind:?}: {worst:?}");
        }
    }

    /// What a frame costs at the laptop's size, as the app does it. Opt in:
    /// `cargo test --release sky::tests::frame_cost -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn frame_cost() {
        // (The last two: a blizzard at 300 %, and the same with two pets walking through it)
        let pets = vec![Walker { key: 0, x: 600.0, y: 1190.0, vx: 60.0, size: 1.0 }, Walker { key: 1, x: 1300.0, y: 1190.0, vx: -160.0, size: 1.25 }];
        for (kind, season, amount, walkers) in [(Kind::Snow, Some(Season::NewYear), 0.5, vec![]), (Kind::Snow, None, 0.5, vec![]), (Kind::Rain, None, 0.5, vec![]), (Kind::Leaves, Some(Season::Halloween), 0.5, vec![]), (Kind::Petals, None, 0.5, vec![]), (Kind::Snow, None, 3.0, vec![]), (Kind::Snow, None, 3.0, pets)] {
            let (mut sky, world) = preview(Some(kind), season, 400.0, (1920.0, 1200.0), 1200.0, now());
            let world = World { amount, walkers, ..world };
            // A storm's air takes a while to fill
            for _ in 0..if amount > 1.0 { 1200 } else { 0 } {
                sky.step(1.0 / 30.0, &world);
            }
            let mut buffers = vec![(vec![0u8; 1920 * 1200 * 4], Held::default()); 2];
            let (mut kept, mut shown) = (Kept::default(), Held::default());
            let (frames, mut paint, mut step, mut tiles) = (300, 0.0, 0.0, 0);
            for f in 0..frames {
                let t = std::time::Instant::now();
                sky.step(1.0 / 30.0, &world);
                step += t.elapsed().as_secs_f64();
                let (px, held) = &mut buffers[f % 2];
                let t = std::time::Instant::now();
                tiles += sky.paint(px, (1920, 1200), 1.0, 0.9, &world, &mut kept, held, &mut shown).count();
                paint += t.elapsed().as_secs_f64();
            }
            let ms = |s: f64| s * 1000.0 / frames as f64;
            println!("{kind:?} {season:?} at {amount}: step {:.2} ms, paint {:.2} ms a frame, {} tiles sent of {}", ms(step), ms(paint), tiles / frames, kept.tiles.on.len());
        }
    }

    #[test]
    fn a_frame_is_drawn_only_where_things_are() {
        let (sky, world) = preview(Some(Kind::Snow), Some(Season::NewYear), 20.0, (800.0, 600.0), 600.0, now());
        let mut px = vec![0u8; 800 * 600 * 4];
        let mut c = Canvas::new(&mut px, 800, 600, 1.0);
        sky.draw(&mut c, &world);
        let share = c.tiles.count() as f32 / c.tiles.on.len() as f32;
        assert!(share > 0.05 && share < 0.9, "{share}");
    }
}
