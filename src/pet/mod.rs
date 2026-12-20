//! A pet living on the screen: a cat, a fox, a panda, a tiger or a lion along its foot, or a
//! bird flying about and perching on the bar (as many as you like, and they see each other). It behaves like one: it has energy (it naps when tired), hunger (fed
//! from a bowl, it asks when it's empty) and wants attention (ignored a while, it comes to find
//! you); it stretches and yawns when it wakes, loafs, grooms, stalks the pointer and pounces,
//! gets the zoomies when the machine is busy, bats a ball about, purrs when petted, dangles when
//! picked up and lands on its feet, and speaks now and then (`Event::Say`; the app plays the
//! sound, made in `sound.rs`).
//!
//! Everything here is plain: `Pet::step` moves it on by a moment and returns what happened;
//! `Pet::draw` makes its picture (`draw.rs`). `app/pet.rs` gives it a surface and the props.

pub mod draw;
pub mod sound;
mod mind;
mod pose;
use pose::pose;

use crate::theme::Theme;
use crate::transition::Chance;
use crate::ui::{Piece, Prim};
use draw::{Extras, Frame, Rig};
pub use sound::Voice;

/// The pet's surface; its feet stand at `FEET` in it (room above for a speech bubble).
pub const W: f32 = 240.0;
pub const H: f32 = 180.0;
pub const FEET: (f32, f32) = (120.0, 146.0);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Species {
    Cat,
    Fox,
    Bird,
    Panda,
    Tiger,
    Lion,
}

impl Species {
    /// Every animal there is, in the order they're offered.
    pub const ALL: [Species; 6] = [Species::Cat, Species::Fox, Species::Bird, Species::Panda, Species::Tiger, Species::Lion];

    pub fn from_name(name: &str) -> Option<Species> {
        let name = name.trim().to_lowercase();
        Species::ALL.into_iter().find(|s| s.name() == name)
    }

    pub fn name(self) -> &'static str {
        match self {
            Species::Cat => "cat",
            Species::Fox => "fox",
            Species::Bird => "bird",
            Species::Panda => "panda",
            Species::Tiger => "tiger",
            Species::Lion => "lion",
        }
    }

    /// Its name as the menus and settings say it.
    pub fn title(self) -> &'static str {
        match self {
            Species::Cat => "Cat",
            Species::Fox => "Fox",
            Species::Bird => "Bird",
            Species::Panda => "Panda",
            Species::Tiger => "Tiger",
            Species::Lion => "Lion",
        }
    }

    /// The next one, for "Another animal".
    pub fn next(self) -> Species {
        let at = Species::ALL.iter().position(|s| *s == self).unwrap_or(0);
        Species::ALL[(at + 1) % Species::ALL.len()]
    }

    /// How big it's drawn beside a cat of the same size setting: a songbird true to size would
    /// be a speck, and the big cats and the panda are bigger (though not true to size either).
    pub fn scale(self) -> f32 {
        match self {
            Species::Bird => 1.35,
            Species::Panda | Species::Tiger | Species::Lion => 1.25,
            _ => 1.0,
        }
    }

    /// How quickly it goes: a panda ambles.
    fn pace(self) -> f32 {
        if self == Species::Panda { 0.7 } else { 1.0 }
    }

    fn grounded(self) -> bool {
        self != Species::Bird
    }
}

/// A pet's place in the list and its animal.
pub type Placed = (usize, Species);

/// The pets on the screen against the ones the list wants, each as (its place in the list, its
/// animal): what becomes of every one shown (its new place and animal, or None: it goes) and
/// the entries left over, to be made. A pet stays itself where it can: first one in the same
/// place as the same animal, then the same animal from another place (one before it was taken
/// out), then the same place as another animal ("Another animal").
pub fn match_pets(shown: &[Placed], wanted: &[Placed]) -> (Vec<Option<Placed>>, Vec<Placed>) {
    let mut fates: Vec<Option<Placed>> = vec![None; shown.len()];
    let mut left: Vec<Option<Placed>> = wanted.iter().copied().map(Some).collect();
    type Same = dyn Fn(Placed, Placed) -> bool;
    let passes: [&Same; 3] = [&|a, b| a == b, &|a, b| a.1 == b.1, &|a, b| a.0 == b.0];
    for same in passes {
        for (i, pet) in shown.iter().enumerate() {
            if fates[i].is_some() {
                continue;
            }
            if let Some(entry) = left.iter_mut().find(|e| e.is_some_and(|e| same(*pet, e))) {
                fates[i] = entry.take();
            }
        }
    }
    (fates, left.into_iter().flatten().collect())
}

/// What it says: a call (meow), hello or thanks (a trill), contentment (a purr), or a complaint.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mood {
    Call,
    Hello,
    Content,
    Complain,
}

/// What it's doing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Act {
    Stand,
    Walk,
    Run,
    Sit,
    Loaf,
    Lie,
    Sleep,
    Groom,
    Stretch,
    Yawn,
    /// Low and still, the hind end wiggling: about to pounce.
    Crouch,
    Pounce,
    /// A paw at the ball.
    Bat,
    Eat,
    /// Picked up, dangling.
    Held,
    Fall,
    // The bird's own
    Fly,
    Hop,
    Peck,
}

/// A small movement on top of what it's doing, the kind that makes an animal look alive
/// rather than posed: a look over its shoulder, up at a sound, down at a smell; an ear flicked,
/// the tail tip flicked, its weight shifted, its head tilted.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Gesture {
    LookBack,
    LookUp,
    Sniff,
    EarFlick,
    TailFlick,
    Shift,
    Tilt,
    /// A shake from nose to tail: snow or rain thrown off.
    Shake,
}

/// A gesture under way: how far in, how long it takes, which way (for a tilt or a shift).
#[derive(Clone, Copy, Debug)]
struct Doing {
    what: Gesture,
    at: f32,
    length: f32,
    side: f32,
}

impl Doing {
    /// How much of it there is now: in, held, out, eased (a flick is quick in, slower out).
    fn amount(&self) -> f32 {
        let u = (self.at / self.length).clamp(0.0, 1.0);
        let (rise, fall) = match self.what {
            Gesture::EarFlick | Gesture::TailFlick => (0.2, 0.6),
            Gesture::Shake => (0.12, 0.3),
            _ => (0.3, 0.35),
        };
        let smooth = |k: f32| k * k * (3.0 - 2.0 * k);
        if u < rise { smooth(u / rise) } else if u > 1.0 - fall { smooth((1.0 - u) / fall) } else { 1.0 }
    }

    /// Its offsets on a pose (`bird`: in the bird's smaller frame).
    fn apply(&self, r: &mut Rig, bird: bool) {
        let k = self.amount();
        let s = if bird { 0.4 } else { 1.0 };
        match self.what {
            Gesture::LookBack => {
                // The head swung back over the shoulder
                r.head.0 -= 9.0 * s * k;
                r.head.1 -= 1.5 * s * k;
                r.tilt -= 0.25 * k;
            }
            Gesture::LookUp => {
                r.head.1 -= 3.5 * s * k;
                r.tilt -= 0.4 * k;
                r.ears = r.ears.max(0.85 + 0.15 * k);
            }
            Gesture::Sniff => {
                r.head.0 += 2.5 * s * k;
                r.head.1 += 6.0 * s * k;
                r.tilt += 0.5 * k;
            }
            Gesture::EarFlick => r.ears -= 0.45 * k,
            Gesture::TailFlick => {
                r.curl += 0.3 * k * self.side;
                r.tail -= 0.25 * k;
            }
            Gesture::Shift => {
                r.hip.0 += 1.6 * s * k * self.side;
                r.shoulder.1 += 0.8 * s * k;
                r.head.0 += 1.0 * s * k * self.side;
            }
            Gesture::Tilt => r.tilt += 0.32 * k * self.side,
            Gesture::Shake => {
                // Fast, the head first and the rest after it, the ears flapping
                let a = (self.at * 42.0).sin();
                let b = (self.at * 42.0 - 1.1).sin();
                r.head.0 += 1.6 * s * k * a;
                r.tilt += 0.45 * k * a;
                r.shoulder.0 += 1.8 * s * k * b;
                r.hip.0 -= 1.4 * s * k * b;
                r.shoulder.1 -= 1.0 * s * k;
                r.ears = (r.ears - 0.5 * k * (0.5 + 0.5 * a)).max(0.0);
                r.curl += 0.4 * k * b;
            }
        }
    }
}

/// What happened in a moment, for the app.
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// It spoke: which sound (and which take of it).
    Say(Voice, u32),
    /// It batted the ball this hard (pixels a second, signed).
    Kick(f32),
    /// It finished the bowl.
    Ate,
    /// It's had enough of the ball.
    Bored,
    /// It shook itself off here: snow (or water, `water`), this much of it (0 to 1).
    Shake { water: bool, amount: f32 },
    /// A snap at what falls, here: caught, if anything's there (`Pet::caught`).
    Snap(f32, f32),
}

/// The weather round a pet, when it falls on its screen.
#[derive(Clone, Copy, Debug, Default)]
pub struct Weather {
    /// How hard it snows, and rains (0 none, 1 the usual, more in a storm).
    pub snow: f32,
    pub rain: f32,
    /// Something coming down low enough to leap at (a leaf, a petal, a big flake).
    pub prey: Option<(f32, f32)>,
}

/// What the pet knows of the screen and of you, each moment.
pub struct World {
    /// The output's size, logical pixels.
    pub size: (f32, f32),
    /// Where feet stand: the screen's foot, or just above a bar down there.
    pub floor: f32,
    /// Where the bird can perch besides the floor: the bar's lower edge, when it's at the top.
    pub perch: Option<f32>,
    /// The pointer, when the shell can see it.
    pub pointer: Option<(f32, f32)>,
    /// Nobody's touched anything for a while.
    pub idle: bool,
    /// How busy the processor is, 0 to 1.
    pub busy: f32,
    /// The music's low notes, 0 to 1, while something plays.
    pub beat: Option<f32>,
    /// A bowl of food on the floor, at this x.
    pub bowl: Option<f32>,
    /// A toy on the floor (a ball, yarn): where, and how fast it's rolling.
    pub ball: Option<(f32, f32)>,
    /// Its bed, at this x on the floor: where it goes to nap.
    pub bed: Option<f32>,
    /// The other pets on the screen.
    pub friends: Vec<Friend>,
    /// What's falling round it.
    pub weather: Weather,
}

/// Another pet, as this one sees it.
#[derive(Clone, Copy, Debug)]
pub struct Friend {
    pub x: f32,
    pub act: Act,
    pub facing: f32,
    pub species: Species,
}

pub struct Pet {
    pub species: Species,
    /// Where its feet are, on the output.
    pub x: f32,
    pub y: f32,
    vx: f32,
    vy: f32,
    /// 1 faces right, −1 left.
    pub facing: f32,
    /// How it's drawn turned: follows `facing` through a moment of facing you, so a turn is a
    /// turn and not a flip.
    turn: f32,
    /// How fast it's going now (it speeds up and slows down rather than starting and stopping
    /// dead), and how brisk this trip is.
    speed: f32,
    trip_pace: f32,
    /// A pause on the way somewhere: seconds left of it.
    pause: f32,
    /// A small movement under way, and when the next one comes.
    doing: Option<Doing>,
    next_gesture: f32,
    /// The pose has arrived (nothing moving toward another), or is far from it (going into a new
    /// one, which wants every frame).
    settled: bool,
    changing: bool,
    pub act: Act,
    /// Seconds left of what it's doing.
    left: f32,
    target: (f32, f32),
    /// How far its legs (or wings) have gone round.
    stride: f32,
    clock: f32,
    /// Needs, 0 to 1: energy (it sleeps when it's low), hunger, wanting attention.
    pub energy: f32,
    pub hunger: f32,
    pub lonely: f32,
    heart: f32,
    /// Purring, contentedly shut-eyed, for a while.
    purr: f32,
    alert: f32,
    bubble: Option<(String, f32)>,
    /// Seconds till the next blink, and how far through one it is.
    blink: f32,
    blinking: f32,
    /// Seconds before it'll leap again, speak again, call out by itself.
    calm: f32,
    hush: f32,
    call_in: f32,
    /// Bats at the ball so far, and how long it'll leave the ball alone.
    bats: u32,
    ball_cool: f32,
    /// Where it was held, and how high it was dropped from.
    grip: (f32, f32),
    dropped_from: f32,
    /// Just woken: a stretch and a yawn first.
    waking: bool,
    /// You're away (nobody's watching it closely).
    away: bool,
    /// What it does when it gets where it's walking (lie down by a friend, nap on its bed).
    after: Option<(Act, f32)>,
    /// The clock its picture moves by: stepped while it's calm, so the same few pictures come
    /// round again and an unchanged one isn't painted at all.
    frame_clock: f32,
    pub rig: Rig,
    look: (f32, f32),
    events: Vec<Event>,
    chance: Chance,
    /// Snow lying on it (0 to 1), and how wet it is: both shaken off.
    pub snowy: f32,
    wet: f32,
    /// It was raining last moment (a start of rain is complained of).
    was_raining: bool,
    /// What it's leaping at, and whether it's still snapping at it.
    prey: Option<(f32, f32)>,
    snapping: bool,
    /// The leap under way was at something falling.
    hunting: bool,
    /// A snowball landed on it: it shakes once it's down.
    shake_after: bool,
}

/// What it says, by animal and mood.
fn words(species: Species, mood: Mood, pick: usize) -> (Voice, &'static str) {
    let pick_of = |list: &[&'static str]| list[pick % list.len()];
    match (species, mood) {
        (Species::Cat, Mood::Call) => (Voice::Meow, pick_of(&["Meow", "Meow!", "Mew?", "Mrrrow"])),
        (Species::Cat, Mood::Hello) => (Voice::Trill, pick_of(&["Mrrp?", "Prrt!", "Mrrp"])),
        (Species::Cat, Mood::Content) => (Voice::Purr, pick_of(&["Purr…", "Prrrrr…"])),
        (Species::Cat, Mood::Complain) => (Voice::Complain, pick_of(&["Mrrow!", "Mrrrowl!"])),
        (Species::Fox, Mood::Content) => (Voice::Yip, pick_of(&["Heh-heh…", "Mrr…"])),
        (Species::Fox, Mood::Complain) => (Voice::Yip, pick_of(&["Yiiip!", "Ack!"])),
        (Species::Fox, _) => (Voice::Yip, pick_of(&["Yip!", "Yip yip!", "Yip?"])),
        (Species::Bird, _) => (Voice::Chirp, pick_of(&["Tweet!", "Chirp chirp!", "Pip?", "Tsip!"])),
        (Species::Panda, Mood::Call) => (Voice::Bleat, pick_of(&["Mehh!", "Baa-ah?", "Mehhh"])),
        (Species::Panda, Mood::Hello) => (Voice::Bleat, pick_of(&["Eep!", "Meh?"])),
        (Species::Panda, Mood::Content) => (Voice::Bleat, pick_of(&["Mmm…", "Munch…"])),
        (Species::Panda, Mood::Complain) => (Voice::Growl, pick_of(&["Hnngh!", "Grr!"])),
        (Species::Tiger, Mood::Call) => (Voice::Roar, pick_of(&["Rrraawr!", "ROAR!", "Aoorr!"])),
        (Species::Tiger, Mood::Hello | Mood::Content) => (Voice::Chuff, pick_of(&["Prff-prff!", "Pff-pff…"])),
        (Species::Tiger, Mood::Complain) => (Voice::Growl, pick_of(&["Grrr!", "Grrrowl!"])),
        (Species::Lion, Mood::Call) => (Voice::Roar, pick_of(&["ROAR!", "Rrroar!", "Hoo-ROAR!"])),
        (Species::Lion, Mood::Hello) => (Voice::Chuff, pick_of(&["Mrrf!", "Hmf!"])),
        (Species::Lion, Mood::Content) => (Voice::Chuff, pick_of(&["Hmmf…", "Mmrf…"])),
        (Species::Lion, Mood::Complain) => (Voice::Growl, pick_of(&["Grrr!", "Grrraah!"])),
    }
}

impl Pet {
    pub fn new(species: Species, x: f32, y: f32, mut chance: Chance) -> Pet {
        let act = if species == Species::Bird { Act::Fly } else { Act::Sit };
        let call_in = 60.0 + chance.unit() * 120.0;
        let rig = pose(species, act, 0.0, 0.0, None);
        Pet {
            species,
            x,
            y,
            vx: 0.0,
            vy: 0.0,
            facing: -1.0,
            turn: -1.0,
            speed: 0.0,
            trip_pace: 1.0,
            pause: 0.0,
            doing: None,
            next_gesture: 2.5 + 3.0 * chance.unit(),
            settled: true,
            changing: false,
            act,
            left: 2.0,
            target: (x, y),
            stride: 0.0,
            clock: 0.0,
            energy: 0.9,
            hunger: 0.2,
            lonely: 0.2,
            heart: 0.0,
            purr: 0.0,
            alert: 0.0,
            bubble: None,
            blink: 3.0,
            blinking: 0.0,
            calm: 0.0,
            hush: 0.0,
            call_in,
            bats: 0,
            ball_cool: 0.0,
            grip: (0.0, 0.0),
            dropped_from: 0.0,
            waking: false,
            away: false,
            after: None,
            frame_clock: 0.0,
            rig,
            look: (0.0, 0.0),
            events: Vec::new(),
            chance,
            snowy: 0.0,
            wet: 0.0,
            was_raining: false,
            prey: None,
            snapping: false,
            hunting: false,
            shake_after: false,
        }
    }

    /// Every pose it has, still, for a snapshot; the last with a heart and words.
    pub fn poses(species: Species) -> Vec<Pet> {
        let acts: &[Act] = if species == Species::Bird {
            &[Act::Stand, Act::Fly, Act::Peck, Act::Groom, Act::Sleep, Act::Stand]
        } else {
            &[Act::Stand, Act::Walk, Act::Run, Act::Sit, Act::Loaf, Act::Lie, Act::Groom, Act::Stretch, Act::Yawn, Act::Crouch, Act::Pounce, Act::Bat, Act::Eat, Act::Held, Act::Sleep, Act::Sit]
        };
        acts.iter()
            .enumerate()
            .map(|(i, act)| {
                let mut pet = Pet::new(species, 0.0, 0.0, Chance::from_clock());
                pet.facing = 1.0;
                pet.turn = 1.0;
                pet.act = *act;
                pet.clock = 0.4 * i as f32;
                pet.rig = pose(species, *act, 0.15 + 0.1 * i as f32, pet.clock, None);
                pet.look = (0.6, 0.2);
                if i == acts.len() - 1 {
                    pet.heart = 1.0;
                    pet.purr = 2.0;
                    pet.rig.eyes = 0.15;
                    pet.bubble = Some((words(species, Mood::Content, 0).1.to_string(), 2.0));
                }
                pet
            })
            .collect()
    }

    /// Says something (a sound, and the words in a bubble), unless it just did.
    fn say(&mut self, mood: Mood) {
        if self.hush > 0.0 {
            return;
        }
        let pick = self.chance.below(8) as usize;
        let (voice, text) = words(self.species, mood, pick);
        self.events.push(Event::Say(voice, (pick % sound::VARIANTS as usize) as u32));
        self.bubble = Some((text.to_string(), if mood == Mood::Content { 2.6 } else { 2.0 }));
        self.hush = 3.0;
    }

    /// Stroked (a click): it purrs, shut-eyed, a heart over it; woken, it trills first.
    pub fn petted(&mut self) {
        self.heart = 1.8;
        self.lonely = (self.lonely - 0.35).max(0.0);
        if self.act == Act::Sleep {
            self.act = Act::Sit;
            self.left = 3.0;
            self.say(Mood::Hello);
            return;
        }
        if matches!(self.act, Act::Walk | Act::Run | Act::Stand) {
            self.act = if self.species.grounded() { Act::Sit } else { Act::Stand };
            self.left = 4.0;
        }
        if self.purr <= 0.0 {
            self.say(Mood::Content);
        }
        self.purr = 3.5;
    }

    /// A notification came: ears up, a look toward the corner they pop up in.
    pub fn notice(&mut self) {
        if !matches!(self.act, Act::Sleep | Act::Held) {
            self.alert = 2.2;
            self.facing = 1.0;
            if self.chance.unit() < 0.3 {
                self.say(Mood::Hello);
            }
        }
    }

    /// How fast it's going along the floor (signed): for its tracks in the snow.
    pub fn motion(&self) -> f32 {
        match self.act {
            Act::Walk | Act::Run => self.speed * self.facing,
            Act::Pounce => self.vx,
            _ => 0.0,
        }
    }

    /// A snowball got it: a start, a jump, a complaint, more snow on it (shaken off once down).
    pub fn hit(&mut self) {
        if self.act == Act::Held {
            return;
        }
        self.snowy = (self.snowy + 0.45).min(1.0);
        self.alert = 1.6;
        self.calm = 3.0;
        self.purr = 0.0;
        self.waking = false;
        self.prey = None;
        self.snapping = false;
        if self.species.grounded() {
            self.act = Act::Fall;
            self.vy = -260.0;
            self.dropped_from = 0.0;
            self.shake_after = true;
        } else {
            self.act = Act::Fly;
            self.left = 0.0;
            self.target = (self.x - self.facing * 160.0, self.y - 140.0);
        }
        self.hush = 0.0;
        self.say(Mood::Complain);
    }

    /// Its snap at something falling caught it.
    pub fn caught(&mut self) {
        self.snapping = false;
        self.lonely = (self.lonely - 0.04).max(0.0);
        if self.chance.unit() < 0.35 {
            self.say(Mood::Hello);
        }
    }

    /// Cats, lions and birds would rather not be out in the rain.
    fn dislikes_rain(&self) -> bool {
        matches!(self.species, Species::Cat | Species::Lion | Species::Bird)
    }

    /// A shake from nose to tail, throwing off its snow (or the rain).
    fn shake(&mut self, water: bool) {
        let amount = if water { self.wet } else { self.snowy };
        self.events.push(Event::Shake { water, amount });
        if water {
            self.wet = 0.0;
        } else {
            self.snowy = 0.0;
        }
        if matches!(self.act, Act::Lie | Act::Loaf | Act::Sleep | Act::Groom) {
            self.act = Act::Stand;
        }
        self.left = self.left.max(1.4);
        self.doing = Some(Doing { what: Gesture::Shake, at: 0.0, length: 0.8 + 0.2 * self.chance.unit(), side: 1.0 });
    }

    /// Picked up at (x, y) on the output.
    pub fn grab(&mut self, x: f32, y: f32) {
        self.grip = (self.x - x, self.y - y);
        self.act = Act::Held;
        self.purr = 0.0;
        if self.chance.unit() < 0.5 {
            self.say(Mood::Hello);
        }
    }

    /// Carried to (x, y).
    pub fn carry(&mut self, x: f32, y: f32, world: &World) {
        if self.act == Act::Held {
            self.x = (x + self.grip.0).clamp(30.0, world.size.0 - 30.0);
            self.y = (y + self.grip.1).clamp(40.0, world.floor);
        }
    }

    /// Let go: it falls, and lands on its feet (the bird flies off).
    pub fn drop_down(&mut self, world: &World) {
        if self.act != Act::Held {
            return;
        }
        self.dropped_from = world.floor - self.y;
        if self.species.grounded() {
            self.act = Act::Fall;
            self.vy = 0.0;
        } else {
            self.act = Act::Fly;
            self.left = 0.0;
        }
    }

    /// How long until the next moment is worth drawing: smooth when it moves fast, a few frames
    /// a second while it sits (breathing, a tail tip), fewer asleep, fewer still when you're
    /// away. A frame costs most of a millisecond, so this is most of what the pet costs.
    pub fn delay(&self) -> std::time::Duration {
        // Still and settled it's drawn seldom; going into a new pose or turning, every frame; a
        // small gesture or the last of a settling, in between
        let still = matches!(self.act, Act::Sit | Act::Loaf | Act::Lie | Act::Groom | Act::Stand | Act::Eat | Act::Peck | Act::Sleep);
        let quiet = self.heart <= 0.0 && self.purr <= 0.0;
        let shaking = self.doing.is_some_and(|d| d.what == Gesture::Shake);
        let ms = if !still || self.changing || self.turn.abs() < 0.999 || !quiet || shaking {
            33
        } else if self.doing.is_some() {
            50
        } else if !self.settled && !matches!(self.act, Act::Groom | Act::Eat | Act::Peck) {
            // (Grooming and eating go on moving by their own clock: they keep their pace)
            66
        } else {
            match self.act {
                Act::Sleep if self.away => 500,
                Act::Sleep => 200,
                _ => 83,
            }
        };
        std::time::Duration::from_millis(ms)
    }

    /// A moment later, `dt` seconds; returns what happened.
    pub fn step(&mut self, dt: f32, world: &World) -> Vec<Event> {
        let dt = dt.clamp(0.0, 0.6);
        self.away = world.idle;
        self.clock += dt;
        for timer in [&mut self.heart, &mut self.purr, &mut self.alert, &mut self.calm, &mut self.hush, &mut self.ball_cool] {
            *timer = (*timer - dt).max(0.0);
        }
        if let Some((_, left)) = &mut self.bubble {
            *left -= dt;
            if *left <= 0.0 {
                self.bubble = None;
            }
        }
        // Needs: tiring while awake (a nap puts it right), hungry over hours, lonely over minutes
        let asleep = self.act == Act::Sleep;
        self.energy = if asleep { (self.energy + dt / 90.0).min(1.0) } else { (self.energy - dt / 1500.0).max(0.0) };
        self.hunger = (self.hunger + dt / 7200.0).min(1.0);
        if !asleep && !world.idle {
            self.lonely = (self.lonely + dt / 900.0).min(1.0);
        }
        // Blinking
        self.blink -= dt;
        if self.blink <= 0.0 {
            self.blinking = 0.16;
            self.blink = 2.5 + 4.0 * self.chance.unit();
        }
        self.blinking = (self.blinking - dt).max(0.0);

        self.live(dt, world);
        self.weather(dt, world);
        self.move_on(dt, world);
        // (While you're away, `live` settles it down instead)
        if self.left <= 0.0 && !world.idle && !matches!(self.act, Act::Pounce | Act::Held | Act::Fall) {
            self.choose(world);
        }

        // It speaks by itself now and then: more often hungry or lonely, never asleep
        self.call_in -= dt;
        if self.call_in <= 0.0 {
            let needy = self.hunger > 0.7 || self.lonely > 0.75;
            self.call_in = if needy { 40.0 + self.chance.unit() * 50.0 } else { 150.0 + self.chance.unit() * 240.0 };
            if !matches!(self.act, Act::Sleep | Act::Held | Act::Eat) && !world.idle {
                let mood = if needy || self.chance.unit() < 0.6 { Mood::Call } else { Mood::Hello };
                self.say(mood);
            }
        }

        let (w, _) = world.size;
        if self.act != Act::Held {
            self.x = self.x.clamp(40.0, (w - 40.0).max(40.0));
            self.y = self.y.min(world.floor).max(40.0);
        }

        // Its eyes on what it's watching: the pointer, the ball, the bowl
        let watch = world.pointer.or(world.ball.map(|(x, _)| (x, world.floor))).or(world.bowl.map(|x| (x, world.floor)));
        let look = watch.map_or((0.0, 0.0), |(px, py)| {
            let (dx, dy) = ((px - self.x) * self.facing, py - (self.y - 35.0));
            let d = dx.hypot(dy).max(1.0);
            (dx / d, dy / d)
        });
        self.look = (self.look.0 + (look.0 - self.look.0) * (dt * 8.0).min(1.0), self.look.1 + (look.1 - self.look.1) * (dt * 8.0).min(1.0));
        // In tenths: the eyes settle rather than creep
        self.look = ((self.look.0 * 10.0).round() / 10.0, (self.look.1 * 10.0).round() / 10.0);

        // The body follows the pose smoothly; walking feet follow the stride directly
        // Calm, its picture moves in steps (six a second, four asleep): breathing and a tail tip
        // read just as well, and between steps the picture is the same, so it isn't painted
        let calm = matches!(self.act, Act::Sit | Act::Loaf | Act::Lie | Act::Sleep | Act::Stand) && world.beat.is_none();
        self.frame_clock = if calm {
            let steps = if self.act == Act::Sleep { 4.0 } else { 6.0 };
            (self.clock * steps).floor() / steps
        } else {
            self.clock
        };
        // Stopped for a moment on the way: standing, looking about
        let posed = if self.pause > 0.0 && self.act == Act::Walk { Act::Stand } else { self.act };
        let mut target = pose(self.species, posed, self.stride, self.frame_clock, world.beat);
        self.gestures(dt);
        if let Some(doing) = &self.doing {
            doing.apply(&mut target, self.species == Species::Bird);
        }
        // Turning round takes a moment (a fifth of a second, end to end)
        let full = dt / 0.2 * 2.0;
        self.turn += (self.facing - self.turn).clamp(-full, full);
        if self.alert > 0.0 {
            target.ears = 1.0;
        } else if world.weather.rain > 0.0 && self.dislikes_rain() {
            // Out in the rain it would rather not be in: ears down
            target.ears = target.ears.min(0.25);
        }
        if self.purr > 0.0 {
            target.eyes = 0.15;
        }
        if self.blinking > 0.0 {
            target.eyes = 0.0;
        }
        // Into a new pose the head leads, the body follows and the tail comes last, not all at
        // once like a puppet; small movements within a pose settle evenly (and so stop)
        let rate = |r: f32| 1.0 - (-dt * r).exp();
        let moving = matches!(self.act, Act::Walk | Act::Run | Act::Pounce | Act::Fly | Act::Hop);
        let changing = self.rig.distance(&target) > 1.5;
        self.changing = changing;
        let (head, body, tail) = if changing { (13.0, 8.0, 4.5) } else { (11.0, 11.0, 11.0) };
        let rates = draw::Rates { head: rate(head), body: rate(body), tail: rate(tail), feet: if moving { 1.0 } else { rate(14.0) } };
        self.rig = self.rig.lerp(&target, &rates);
        // Close enough is there: a pose that has arrived stops changing
        self.settled = self.rig.distance(&target) < 0.08;
        if self.settled {
            self.rig = target;
        }
        std::mem::take(&mut self.events)
    }


    /// The animal sitting (a bird perched) and looking out, in its coat: a 240×180 piece with
    /// its feet at `FEET`, for the settings' pictures.
    pub fn portrait(species: Species, coat: &str, t: &Theme) -> Piece {
        let mut pet = Pet::new(species, 0.0, 0.0, Chance::new(7));
        pet.facing = 1.0;
        pet.turn = 1.0;
        pet.act = if species.grounded() { Act::Sit } else { Act::Stand };
        pet.rig = pose(species, pet.act, 0.0, 0.0, None);
        pet.look = (0.5, 0.15);
        pet.draw(t, &draw::coat(species, coat, t), 1.0, 0.0)
    }

    /// Its picture on its surface, with what's round it.
    pub fn draw(&self, t: &Theme, coat: &draw::Coat, size: f32, floor: f32) -> Piece {
        let mut piece = Piece::new("pet", W, H);
        // A songbird drawn true to size next to a cat would be a speck
        // Mid-turn it's drawn narrower, as if turned toward you, never quite edge-on
        let f = self.turn.signum() * (0.22 + 0.78 * self.turn.abs());
        let fr = Frame { feet: FEET, f, s: size * self.species.scale() };
        let extras = Extras {
            heart: self.heart,
            alert: self.alert > 0.0,
            asleep: self.act == Act::Sleep,
            happy: self.purr > 0.0 && self.act != Act::Sleep,
            bubble: self.bubble.as_ref().map(|(text, left)| (text.as_str(), (*left / 0.4).min(1.0))),
            ground: ((floor - self.y) / size).max(0.0),
            look: self.look,
            // In twentieths: it builds up in steps, not a new picture every frame
            snow: (self.snowy * 20.0).round() / 20.0,
        };
        let mut prims: Vec<Prim> = Vec::new();
        match self.species {
            Species::Bird => draw::bird(&mut prims, &fr, &self.rig, coat, self.frame_clock, &extras),
            _ => draw::quadruped(&mut prims, &fr, &self.rig, coat, self.species, self.frame_clock, &extras),
        }
        draw::snow_on(&mut prims, &fr, &self.rig, self.species, extras.snow);
        let top = (FEET.0 + self.rig.head.0 * f * fr.s, FEET.1 + (self.rig.head.1 - 10.0) * fr.s);
        draw::extras(&mut prims, t, top, (W, H), &extras, self.frame_clock);
        piece.prims = prims;
        piece
    }
}

/// The picture cut down to what's drawn in it (and placed there on the surface): a sparrow
/// takes a corner of its 240×180 surface, and only that corner is painted, composed and sent
/// when it moves. Left whole if it holds anything it can't measure.
pub fn tighten(piece: &mut Piece) {
    let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    let mut grow = |x: f32, y: f32, pad: f32| {
        x0 = x0.min(x - pad);
        y0 = y0.min(y - pad);
        x1 = x1.max(x + pad);
        y1 = y1.max(y + pad);
    };
    for prim in &piece.prims {
        match prim {
            Prim::Shape { points, .. } => points.iter().for_each(|&(x, y)| grow(x, y, 1.0)),
            Prim::Line { points, width, .. } => points.iter().for_each(|&(x, y)| grow(x, y, width / 2.0 + 1.0)),
            Prim::Rect { x, y, w, h, .. } => {
                grow(*x, *y, 1.0);
                grow(x + w, y + h, 1.0);
            }
            Prim::Text { x, y, text, font, .. } => {
                // Generously: a little wider and taller than any of these letters are
                grow(*x, *y, 2.0);
                grow(x + font.size * 0.75 * text.chars().count() as f32, y + font.size * 1.5, 2.0);
            }
            _ => return,
        }
    }
    if x0 > x1 {
        return;
    }
    let (x0, y0) = (x0.floor().max(0.0), y0.floor().max(0.0));
    let (x1, y1) = (x1.ceil().min(piece.w), y1.ceil().min(piece.h));
    if x1 <= x0 || y1 <= y0 {
        return;
    }
    for prim in &mut piece.prims {
        match prim {
            Prim::Shape { points, .. } | Prim::Line { points, .. } => points.iter_mut().for_each(|p| *p = (p.0 - x0, p.1 - y0)),
            Prim::Rect { x, y, .. } | Prim::Text { x, y, .. } => {
                *x -= x0;
                *y -= y0;
            }
            _ => {}
        }
    }
    piece.x += x0;
    piece.y += y0;
    piece.w = x1 - x0;
    piece.h = y1 - y0;
}

#[cfg(test)]
mod tests;
