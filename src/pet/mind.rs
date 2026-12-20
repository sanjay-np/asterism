//! What a pet decides: living from moment to moment, small gestures, walking, and choosing
//! what to do next by its needs.

use super::*;

impl Pet {
    /// What it decides to do this moment, besides finishing what it's at.
    pub(super) fn live(&mut self, dt: f32, world: &World) {
        let busy_with = matches!(self.act, Act::Held | Act::Fall | Act::Pounce | Act::Eat | Act::Bat | Act::Stretch | Act::Yawn);

        // You're away: it settles down to sleep (the bird lands first). Back: it wakes slowly
        if world.idle {
            // To its bed first, if it has one
            if let Some(bed) = world.bed
                && self.species.grounded()
                && (self.x - bed).abs() > 6.0
                && !matches!(self.act, Act::Held | Act::Fall | Act::Walk)
            {
                self.go(Act::Walk, bed, world.floor);
                self.after = Some((Act::Lie, 2.0));
                return;
            }
            if self.act == Act::Walk {
                return;
            }
            if !matches!(self.act, Act::Sleep | Act::Held | Act::Fall) {
                if self.species == Species::Bird && self.y < world.floor - 1.0 && world.perch.is_none_or(|p| (self.y - p).abs() > 1.0) {
                    self.act = Act::Fly;
                    self.target = (self.x, world.floor);
                } else if self.species.grounded() && self.act != Act::Lie {
                    self.act = Act::Lie;
                    self.left = 3.0;
                } else if self.act == Act::Lie && self.left <= 0.0 || !self.species.grounded() {
                    self.act = Act::Sleep;
                }
            }
            if self.act == Act::Sleep {
                self.left = 10_000.0;
            }
            return;
        }
        if self.act == Act::Sleep && self.left > 1000.0 {
            // Woken by your return: a stretch, a yawn, a hello
            self.waking = true;
            self.act = if self.species.grounded() { Act::Stretch } else { Act::Stand };
            self.left = 1.6;
            return;
        }
        if busy_with || self.act == Act::Sleep {
            return;
        }

        // A friend running at it: a game of chase, it runs off
        if self.species.grounded()
            && self.energy > 0.3
            && let Some(friend) = world.friends.iter().find(|f| f.act == Act::Run && f.species != Species::Bird && (self.x - f.x).abs() < 170.0 && (self.x - f.x).signum() == f.facing)
            && self.act != Act::Run
        {
            let away = (self.x - friend.x).signum();
            let (w, _) = world.size;
            let spot = (self.x + away * 260.0).clamp(60.0, w - 60.0);
            // Cornered: back past it instead
            let spot = if (spot - self.x).abs() < 60.0 { (friend.x - away * 200.0).clamp(60.0, w - 60.0) } else { spot };
            self.go(Act::Run, spot, world.floor);
            self.after = Some((Act::Sit, 2.0));
            return;
        }

        // Food out and hungry at all: to the bowl
        if let Some(bowl) = world.bowl
            && self.hunger > 0.08
        {
            let side = if self.x < bowl { -1.0 } else { 1.0 };
            let spot = bowl + side * if self.species.grounded() { 24.0 } else { 12.0 };
            if (self.x - spot).abs() < 6.0 && (self.y - world.floor).abs() < 2.0 {
                self.facing = -side;
                self.act = if self.species.grounded() { Act::Eat } else { Act::Peck };
                self.left = 7.0;
            } else if self.species.grounded() {
                self.go(Act::Walk, spot, world.floor);
            } else {
                self.go(Act::Fly, spot, world.floor);
            }
            return;
        }

        // A ball rolling about: after it, a paw at it
        if let Some((ball, speed)) = world.ball
            && self.species.grounded()
            && self.energy > 0.15
            && self.ball_cool <= 0.0
        {
            let dx = ball - self.x;
            if dx.abs() < 26.0 && speed.abs() < 140.0 {
                self.facing = dx.signum();
                self.act = Act::Bat;
                self.left = 0.45;
                self.bats += 1;
                let strength = 220.0 + 260.0 * self.chance.unit();
                // Now and then the other way, the way a cat bats a toy back and forth
                let way = if self.chance.unit() < 0.25 { -1.0 } else { 1.0 };
                self.events.push(Event::Kick(self.facing * way * strength));
                if self.bats >= 6 + self.chance.below(5) as u32 {
                    self.bats = 0;
                    self.ball_cool = 60.0;
                    self.events.push(Event::Bored);
                }
                self.lonely = (self.lonely - 0.05).max(0.0);
                self.energy = (self.energy - 0.01).max(0.0);
            } else if dx.abs() >= 26.0 {
                self.go(Act::Run, ball - dx.signum() * 18.0, world.floor);
            }
            return;
        }

        // The pointer: stalked and pounced on when it's low and near, followed when it's far,
        // watched when it's up high
        if let Some((px, py)) = world.pointer
            && (px - self.x).abs() < 520.0
            && self.energy > 0.2
        {
            let dx = px - self.x;
            if self.species.grounded() {
                // Low and near: stalked; otherwise run over and sit to watch it
                let low = py > world.floor - 150.0;
                if low && dx.abs() < 160.0 && self.calm <= 0.0 {
                    if self.act != Act::Crouch {
                        self.facing = dx.signum();
                        self.act = Act::Crouch;
                        self.left = 0.8 + 0.9 * self.chance.unit();
                    }
                } else if dx.abs() > 90.0 {
                    self.go(Act::Run, px - dx.signum() * 60.0, world.floor);
                } else if matches!(self.act, Act::Walk | Act::Run | Act::Stand) {
                    self.facing = dx.signum();
                    self.act = Act::Sit;
                    self.left = 2.0;
                }
            } else if self.act != Act::Fly || (self.target.0 - px).abs() > 60.0 {
                // The bird comes down near it
                let spot = (px - dx.signum() * 50.0, if py < world.floor - 200.0 { world.perch.unwrap_or(world.floor) } else { world.floor });
                self.go(Act::Fly, spot.0, spot.1);
            }
            return;
        }

        // Lonely, and you're nowhere it can see: it calls (in `step`); hungry, the same
        let _ = dt;
    }

    /// What the weather does to it: snow builds up on it while it keeps still and is shaken
    /// off; rain soaks it (and is shaken off once it stops, or when it's had enough); something
    /// coming down near it is leapt at.
    pub(super) fn weather(&mut self, dt: f32, world: &World) {
        let w = world.weather;
        let still = matches!(self.act, Act::Sit | Act::Loaf | Act::Lie | Act::Sleep | Act::Stand | Act::Groom | Act::Eat | Act::Peck);
        if w.snow > 0.0 && still {
            // About forty seconds to be well covered in an ordinary snowfall
            self.snowy = (self.snowy + dt * 0.025 * w.snow.min(2.5)).min(1.0);
        } else if matches!(self.act, Act::Run | Act::Pounce | Act::Fly) {
            self.snowy = (self.snowy - dt * 0.3).max(0.0);
        } else if self.act == Act::Walk {
            self.snowy = (self.snowy - dt * 0.03).max(0.0);
        }
        let raining = w.rain > 0.0;
        if raining && self.act != Act::Held {
            // Soaked through in about half a minute of ordinary rain
            self.wet = (self.wet + dt * 0.022 * w.rain.min(2.5)).min(1.0);
        }
        if raining && !self.was_raining && self.dislikes_rain() && self.act != Act::Sleep && self.chance.unit() < 0.6 {
            self.say(Mood::Complain);
        }
        self.was_raining = raining;
        let shaking = self.doing.is_some_and(|d| d.what == Gesture::Shake);
        let free = !matches!(self.act, Act::Held | Act::Fall | Act::Pounce | Act::Crouch | Act::Sleep | Act::Eat | Act::Bat) && !shaking && !world.idle;
        if free {
            // Covered, or the snow has stopped and there's some on it; soaked, or the rain over
            if self.snowy > 0.75 || (self.snowy > 0.2 && w.snow <= 0.0 && self.chance.unit() < dt * 0.3) {
                return self.shake(false);
            }
            if self.wet > 0.7 || (self.wet > 0.15 && !raining && self.chance.unit() < dt * 0.4) {
                return self.shake(true);
            }
        }
        if !raining {
            self.wet = (self.wet - dt * 0.004).max(0.0);
        }
        // A leaf, a petal or a big flake coming down close: crouch, and leap at it
        if let Some((px, py)) = w.prey
            && self.species.grounded()
            && self.energy > 0.35
            && self.calm <= 0.0
            && matches!(self.act, Act::Sit | Act::Stand | Act::Walk | Act::Loaf)
            && (px - self.x).abs() < 110.0
            && self.chance.unit() < dt * if self.species == Species::Panda { 0.08 } else { 0.3 }
        {
            self.facing = if px >= self.x { 1.0 } else { -1.0 };
            self.act = Act::Crouch;
            self.left = 0.3 + 0.3 * self.chance.unit();
            self.prey = Some((px, py));
        }
    }

    /// Off somewhere, walking, running or flying (each trip at its own pace).
    pub(super) fn go(&mut self, act: Act, x: f32, y: f32) {
        if !matches!(self.act, Act::Walk | Act::Run) {
            self.trip_pace = 0.85 + 0.3 * self.chance.unit();
        }
        self.act = act;
        self.target = (x, y);
        self.left = 20.0;
    }

    /// Now and then, while it's still (or stopped on its way), a small movement: which, by
    /// what it's doing; one at a time, a few seconds apart, never on a beat.
    pub(super) fn gestures(&mut self, dt: f32) {
        if let Some(doing) = &mut self.doing {
            doing.at += dt;
            if doing.at >= doing.length {
                self.doing = None;
            }
            return;
        }
        let still = matches!(self.act, Act::Sit | Act::Stand | Act::Loaf | Act::Lie) || (self.act == Act::Walk && self.pause > 0.0);
        if !still {
            return;
        }
        self.next_gesture -= dt;
        if self.next_gesture > 0.0 {
            return;
        }
        self.next_gesture = 1.5 + 4.5 * self.chance.unit();
        let lying = matches!(self.act, Act::Loaf | Act::Lie);
        let roll = self.chance.unit();
        let what = if self.species == Species::Bird {
            [Gesture::LookBack, Gesture::Tilt, Gesture::TailFlick, Gesture::LookUp][(roll * 4.0) as usize % 4]
        } else if lying {
            // Lying down: mostly ears, tail and a look about
            [Gesture::EarFlick, Gesture::TailFlick, Gesture::LookUp, Gesture::Tilt, Gesture::EarFlick][(roll * 5.0) as usize % 5]
        } else {
            let standing = self.act != Act::Sit;
            match (roll * 9.0) as usize {
                0 => Gesture::LookBack,
                1 => Gesture::LookUp,
                2 if standing => Gesture::Sniff,
                2 | 3 => Gesture::EarFlick,
                4 | 5 => Gesture::TailFlick,
                6 => Gesture::Shift,
                _ => Gesture::Tilt,
            }
        };
        let length = match what {
            Gesture::EarFlick => 0.35,
            Gesture::TailFlick => 0.55 + 0.2 * self.chance.unit(),
            Gesture::LookBack | Gesture::Sniff => 1.2 + 1.0 * self.chance.unit(),
            _ => 0.9 + 0.9 * self.chance.unit(),
        };
        let side = if self.chance.unit() < 0.5 { -1.0 } else { 1.0 };
        self.doing = Some(Doing { what, at: 0.0, length, side });
    }

    /// Movement for what it's doing.
    pub(super) fn move_on(&mut self, dt: f32, world: &World) {
        let fast = world.busy > 0.75;
        match self.act {
            Act::Held => {
                self.stride += dt * 3.0;
            }
            Act::Fall => {
                self.vy += 1100.0 * dt;
                self.y += self.vy * dt;
                if self.y >= world.floor {
                    self.y = world.floor;
                    self.vy = 0.0;
                    self.act = Act::Sit;
                    self.left = 2.5;
                    if self.dropped_from > 260.0 {
                        self.say(Mood::Complain);
                    }
                    if self.shake_after {
                        self.shake_after = false;
                        self.shake(false);
                    }
                }
            }
            Act::Walk | Act::Run => {
                let running = self.act == Act::Run;
                let top = self.species.pace()
                    * self.trip_pace
                    * match (self.act, fast) {
                        (Act::Run, _) => 200.0,
                        (_, true) => 120.0,
                        _ => 42.0,
                    };
                let dx = self.target.0 - self.x;
                if dx.abs() < 1.5 {
                    self.speed = 0.0;
                    self.pause = 0.0;
                    (self.act, self.left) = self.after.take().unwrap_or((Act::Stand, 1.0 + 2.0 * self.chance.unit()));
                    // Arrived: a look about, as often as not
                    if self.doing.is_none() && self.chance.unit() < 0.5 {
                        self.next_gesture = 0.3;
                    }
                } else {
                    // The other way: it slows and turns round first
                    if dx.signum() != self.facing {
                        self.facing = dx.signum();
                        self.speed *= 0.25;
                    }
                    // Now and then on a longer walk it stops a moment to look about or sniff
                    self.pause = (self.pause - dt).max(0.0);
                    if !running && self.pause <= 0.0 && dx.abs() > 150.0 && self.chance.unit() < dt * 0.12 {
                        self.pause = 0.8 + 1.4 * self.chance.unit();
                        self.next_gesture = 0.15;
                    }
                    // Up to its pace, and slowing to stop just where it's going
                    let (speed_up, brake) = if running { (650.0, 520.0) } else { (150.0, 120.0) };
                    let can_stop = (2.0 * brake * dx.abs()).sqrt();
                    let want = if self.pause > 0.0 { 0.0 } else { top.min(can_stop.max(8.0)) };
                    self.speed = if want > self.speed { (self.speed + speed_up * dt).min(want) } else { (self.speed - brake * 1.6 * dt).max(want) };
                    let step = (self.speed * dt).min(dx.abs());
                    self.x += step * self.facing;
                    // Legs go round once every ~34 pixels walking, ~60 running (a longer reach)
                    self.stride += step / if running { 60.0 } else { 34.0 };
                }
                self.y = world.floor;
                if self.pause <= 0.0 {
                    self.left -= dt;
                }
            }
            Act::Crouch => {
                self.left -= dt;
                if self.left <= 0.0 {
                    // The leap: at what's falling, as high as it is, or at the pointer
                    self.act = Act::Pounce;
                    if let Some((px, py)) = self.prey.take() {
                        let up = (world.floor - py).clamp(20.0, 80.0);
                        self.vy = -(2.0 * 1100.0 * up).sqrt();
                        let flight = -2.0 * self.vy / 1100.0;
                        self.vx = (px - self.x).clamp(-150.0, 150.0) / flight.max(0.3);
                        self.snapping = true;
                        self.hunting = true;
                    } else {
                        self.vy = -320.0;
                        let reach = world.pointer.map_or(90.0, |(px, _)| (px - self.x).abs().clamp(40.0, 150.0));
                        self.vx = self.facing * reach / 0.6;
                    }
                }
            }
            Act::Pounce => {
                self.vy += 1100.0 * dt;
                self.y += self.vy * dt;
                self.x += self.vx * dt;
                if self.snapping {
                    // Its jaws (or paws) up front: whatever's there is caught
                    self.events.push(Event::Snap(self.x + self.facing * 16.0, self.y - 30.0));
                }
                if self.y >= world.floor {
                    self.snapping = false;
                    self.y = world.floor;
                    self.vy = 0.0;
                    self.act = Act::Sit;
                    self.left = 1.5;
                    // After a leap at something falling, a longer while before the next: it
                    // watches the snow more than it hunts it
                    self.calm = if std::mem::take(&mut self.hunting) { 8.0 + 10.0 * self.chance.unit() } else { 4.0 };
                    self.energy = (self.energy - 0.02).max(0.0);
                    self.lonely = (self.lonely - 0.08).max(0.0);
                }
            }
            Act::Fly => {
                let (dx, dy) = (self.target.0 - self.x, self.target.1 - self.y);
                let distance = dx.hypot(dy);
                let speed = if fast { 260.0 } else { 150.0 };
                self.stride += dt;
                if distance < 3.0 {
                    let landed = world.perch.into_iter().chain([world.floor]).any(|p| (self.y - p).abs() < 2.0);
                    if landed {
                        self.act = if world.idle { Act::Sleep } else { Act::Stand };
                        self.left = 2.0 + 4.0 * self.chance.unit();
                    } else {
                        self.left = 0.0;
                    }
                } else {
                    if dx.abs() > 1.0 {
                        self.facing = dx.signum();
                    }
                    let step = (speed * dt).min(distance);
                    self.x += dx / distance * step;
                    self.y += dy / distance * step;
                }
                self.left -= dt;
            }
            Act::Hop => {
                // Small hops along where it's perched
                self.vy += 900.0 * dt;
                self.y += self.vy * dt;
                self.x += self.facing * 70.0 * dt;
                let ground = world.perch.filter(|p| (self.target.1 - p).abs() < 2.0).unwrap_or(world.floor);
                if self.y >= ground {
                    self.y = ground;
                    self.left -= 1.0;
                    if self.left > 0.0 {
                        self.vy = -170.0;
                    } else {
                        self.act = Act::Stand;
                        self.left = 1.0 + self.chance.unit() * 2.0;
                    }
                }
            }
            Act::Eat | Act::Peck => {
                self.left -= dt;
                if self.left <= 0.0 {
                    self.hunger = 0.0;
                    self.events.push(Event::Ate);
                    self.act = if self.species.grounded() { Act::Sit } else { Act::Stand };
                    self.left = 2.0;
                    self.say(Mood::Hello);
                }
            }
            Act::Stretch | Act::Yawn => {
                self.left -= dt;
                if self.left <= 0.0 && self.waking {
                    if self.act == Act::Stretch {
                        self.act = Act::Yawn;
                        self.left = 1.3;
                    } else {
                        self.waking = false;
                        self.act = Act::Sit;
                        self.left = 2.0;
                        self.say(Mood::Hello);
                    }
                }
            }
            _ => {
                self.left -= dt;
                if self.species.grounded() {
                    self.y = world.floor;
                }
            }
        }
    }

    pub(super) fn choose(&mut self, world: &World) {
        let (w, h) = world.size;
        let roll = self.chance.unit();
        let anywhere = 60.0 + self.chance.unit() * (w - 120.0).max(1.0);
        if !self.species.grounded() {
            self.left = 2.0 + 3.0 * self.chance.unit();
            let on = |p: f32| (self.y - p).abs() < 2.0;
            let perched = on(world.floor) || world.perch.is_some_and(on);
            self.act = if !perched || roll < 0.35 {
                let air = 0.15 * h + self.chance.unit() * (world.floor - 80.0 - 0.15 * h).max(1.0);
                let pick = self.chance.unit();
                self.target = if pick < 0.35 { (anywhere, air) } else if pick < 0.7 { (anywhere, world.perch.unwrap_or(world.floor)) } else { (anywhere, world.floor) };
                self.left = 15.0;
                Act::Fly
            } else if roll < 0.55 {
                self.facing = if self.chance.unit() < 0.5 { -1.0 } else { 1.0 };
                self.target = (self.x, self.y);
                self.vy = -170.0;
                self.left = 2.0 + self.chance.below(3) as f32;
                Act::Hop
            } else if roll < 0.7 {
                Act::Peck
            } else if roll < 0.82 {
                Act::Groom
            } else if self.energy < 0.4 && roll < 0.9 {
                self.left = 20.0;
                Act::Sleep
            } else {
                Act::Stand
            };
            return;
        }
        // Tired: to its bed if it has one, lie down, then a nap
        if self.energy < 0.25 {
            if let Some(bed) = world.bed
                && (self.x - bed).abs() > 6.0
            {
                self.go(Act::Walk, bed, world.floor);
                self.after = Some((Act::Lie, 4.0));
                return;
            }
            (self.act, self.left) = if self.act == Act::Lie { (Act::Sleep, 30.0 + 40.0 * self.chance.unit()) } else { (Act::Lie, 4.0) };
            return;
        }
        // A friend about: go and say hello, start a chase, or lie down by it while it sleeps
        if let Some(friend) = world.friends.iter().filter(|f| f.species != Species::Bird).min_by(|a, b| (a.x - self.x).abs().total_cmp(&(b.x - self.x).abs())).copied()
            && roll < 0.3
        {
            let side = if self.x < friend.x { -1.0 } else { 1.0 };
            let beside = (friend.x + side * 46.0).clamp(60.0, w - 60.0);
            if friend.act == Act::Sleep {
                self.go(Act::Walk, beside, world.floor);
                self.after = Some((Act::Sleep, 30.0 + 30.0 * self.chance.unit()));
            } else if roll < 0.12 && self.energy > 0.5 && (friend.x - self.x).abs() > 80.0 {
                self.go(Act::Run, friend.x, world.floor);
                self.after = Some((Act::Stand, 1.0));
            } else if (friend.x - self.x).abs() > 70.0 {
                self.go(Act::Walk, beside, world.floor);
                self.after = Some((Act::Sit, 4.0));
                if self.chance.unit() < 0.4 {
                    self.say(Mood::Hello);
                }
            } else {
                self.facing = -side;
                self.act = Act::Sit;
                self.left = 4.0;
            }
            return;
        }
        // Rain, and it's an animal that minds: it hunkers down (on its bed if it has one)
        if world.weather.rain > 0.0 && self.dislikes_rain() && roll < 0.75 {
            if let Some(bed) = world.bed
                && (self.x - bed).abs() > 6.0
            {
                self.go(Act::Walk, bed, world.floor);
                self.after = Some((Act::Loaf, 12.0));
            } else {
                (self.act, self.left) = (Act::Loaf, 8.0 + 8.0 * self.chance.unit());
            }
            return;
        }
        // Lonely or hungry: it comes over to the middle of the screen to ask
        if (self.hunger > 0.7 || self.lonely > 0.8) && roll < 0.3 {
            let spot = w / 2.0 + (self.chance.unit() - 0.5) * 200.0;
            self.go(Act::Walk, spot, world.floor);
            return;
        }
        // The machine racing: the zoomies, back and forth
        if world.busy > 0.75 && roll < 0.35 {
            self.go(Act::Run, anywhere, world.floor);
            return;
        }
        // Music: it sits and sways with it
        if world.beat.is_some() && roll < 0.4 {
            self.act = Act::Sit;
            self.left = 6.0;
            return;
        }
        let r = self.chance.unit();
        (self.act, self.left) = if r < 0.22 {
            (Act::Sit, 4.0 + 6.0 * self.chance.unit())
        } else if r < 0.46 {
            // Mostly a stroll nearby; now and then across the screen
            let side = if self.chance.unit() < 0.5 { -1.0 } else { 1.0 };
            let near = (self.x + side * (80.0 + 340.0 * self.chance.unit())).clamp(60.0, (w - 60.0).max(60.0));
            self.target = (if self.chance.unit() < 0.25 { anywhere } else { near }, world.floor);
            self.trip_pace = 0.85 + 0.3 * self.chance.unit();
            (Act::Walk, 30.0)
        } else if r < 0.58 {
            (Act::Loaf, 8.0 + 10.0 * self.chance.unit())
        } else if r < 0.7 {
            (Act::Groom, 3.5 + 3.0 * self.chance.unit())
        } else if r < 0.78 {
            (Act::Lie, 6.0 + 8.0 * self.chance.unit())
        } else if r < 0.84 {
            (Act::Stretch, 1.6)
        } else if r < 0.9 {
            (Act::Yawn, 1.3)
        } else if r < 0.96 {
            (Act::Stand, 2.0 + 2.0 * self.chance.unit())
        } else {
            (Act::Sleep, 15.0 + 25.0 * self.chance.unit())
        };
        if self.act == Act::Walk {
            self.left = 30.0;
        }
        // A nap is taken on its bed, if it has one
        if self.act == Act::Sleep
            && let Some(bed) = world.bed
            && (self.x - bed).abs() > 6.0
        {
            let nap = self.left;
            self.go(Act::Walk, bed, world.floor);
            self.after = Some((Act::Sleep, nap));
        }
    }
}
