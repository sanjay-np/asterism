use super::*;

fn world() -> World {
    World { size: (1920.0, 1200.0), floor: 1200.0, perch: Some(36.0), pointer: None, idle: false, busy: 0.1, beat: None, bowl: None, ball: None, bed: None, friends: Vec::new(), weather: Weather::default() }
}

#[test]
fn a_pet_is_painted_only_where_it_is() {
    let theme = Theme::new(&crate::config::Config::default());
    for species in Species::ALL {
        let pet = Pet::new(species, 500.0, 1200.0, Chance::new(3));
        let whole = pet.draw(&theme, &draw::coat(species, "", &theme), 0.7, 1200.0);
        let mut tight = whole.clone();
        tighten(&mut tight);
        // Much smaller than its surface, and every point drawn is still inside it, where it was
        assert!(tight.w * tight.h < whole.w * whole.h * 0.5, "{species:?}: {}×{}", tight.w, tight.h);
        for (a, b) in whole.prims.iter().zip(&tight.prims) {
            if let (Prim::Shape { points: pa, .. }, Prim::Shape { points: pb, .. }) = (a, b) {
                for (p, q) in pa.iter().zip(pb) {
                    assert!(q.0 >= 0.0 && q.1 >= 0.0 && q.0 <= tight.w && q.1 <= tight.h);
                    assert!((q.0 + tight.x - p.0).abs() < 0.01 && (q.1 + tight.y - p.1).abs() < 0.01);
                }
            }
        }
    }
}

#[test]
fn walks_ease_in_and_out_and_turns_take_a_moment() {
    let w = world();
    let mut pet = Pet::new(Species::Cat, 500.0, w.floor, Chance::new(21));
    pet.next_gesture = 1000.0;
    pet.facing = 1.0;
    pet.turn = 1.0;
    pet.go(Act::Walk, 700.0, w.floor);
    let mut speeds = Vec::new();
    for _ in 0..400 {
        pet.step(0.033, &w);
        speeds.push(pet.speed);
        if pet.act != Act::Walk {
            break;
        }
    }
    // It got there, starting slowly, at its pace in the middle, slowing at the end
    assert!((pet.x - 700.0).abs() < 2.0 && pet.act != Act::Walk, "at {} doing {:?}", pet.x, pet.act);
    let top = speeds.iter().cloned().fold(0.0, f32::max);
    assert!(speeds[0] < top * 0.3, "starts at {} of {top}", speeds[0]);
    let last_moving = speeds.iter().rev().find(|v| **v > 0.0).copied().unwrap_or(0.0);
    assert!(last_moving < top * 0.5, "ends at {last_moving} of {top}");
    // Back the other way: drawn turning through narrow, not flipped at once
    pet.go(Act::Walk, 300.0, w.floor);
    pet.step(0.033, &w);
    assert!(pet.turn > -0.9 && pet.turn < 1.0, "mid-turn at {}", pet.turn);
    for _ in 0..10 {
        pet.step(0.033, &w);
    }
    assert_eq!(pet.turn, -1.0);
}

#[test]
fn a_still_pet_moves_a_little_now_and_then() {
    let w = world();
    let mut pet = Pet::new(Species::Fox, 900.0, w.floor, Chance::new(22));
    pet.act = Act::Sit;
    pet.left = 1000.0;
    let mut gestures = 0;
    let mut was = false;
    for _ in 0..(40.0 / 0.05) as usize {
        pet.step(0.05, &w);
        let now = pet.doing.is_some();
        if now && !was {
            gestures += 1;
        }
        was = now;
    }
    // Every few seconds, not all the time, and each one ends
    assert!((4..=25).contains(&gestures), "{gestures} gestures in 40 s");
    pet.next_gesture = 1000.0;
    run(&mut pet, &w, 3.0);
    assert!(pet.doing.is_none() && pet.settled);
}

#[test]
fn pets_keep_themselves_as_the_list_changes() {
    use Species::*;
    // Nothing changed: everyone stays
    let shown = [(0, Cat), (1, Fox), (2, Panda)];
    assert_eq!(match_pets(&shown, &shown), (vec![Some((0, Cat)), Some((1, Fox)), Some((2, Panda))], vec![]));
    // The fox taken out: it goes, the panda moves up a place and stays the panda
    assert_eq!(match_pets(&shown, &[(0, Cat), (1, Panda)]), (vec![Some((0, Cat)), None, Some((1, Panda))], vec![]));
    // The fox turned into a lion: the same pet, another animal
    assert_eq!(match_pets(&shown, &[(0, Cat), (1, Lion), (2, Panda)]).0[1], Some((1, Lion)));
    // A fourth added, and two of a kind
    let (fates, new) = match_pets(&shown, &[(0, Cat), (1, Fox), (2, Panda), (3, Cat)]);
    assert!(fates.iter().all(Option::is_some));
    assert_eq!(new, vec![(3, Cat)]);
    // Any number at all
    let many: Vec<(usize, Species)> = (0..40).map(|i| (i, Species::ALL[i % Species::ALL.len()])).collect();
    let (fates, new) = match_pets(&many[..10], &many);
    assert_eq!((fates.iter().flatten().count(), new.len()), (10, 30));
}

#[test]
fn runs_off_when_a_friend_chases_it() {
    let mut pet = Pet::new(Species::Cat, 1000.0, 1200.0, Chance::new(11));
    let mut w = world();
    // A fox running at it from the left
    w.friends = vec![Friend { x: 880.0, act: Act::Run, facing: 1.0, species: Species::Fox }];
    run(&mut pet, &w, 0.5);
    assert_eq!(pet.act, Act::Run, "fled");
    assert!(pet.x > 1000.0, "away from the fox, to {}", pet.x);
}

#[test]
fn sleeps_on_its_bed() {
    // Away: it walks to its bed first, then sleeps there
    let mut pet = Pet::new(Species::Cat, 400.0, 1200.0, Chance::new(12));
    let mut w = world();
    w.bed = Some(900.0);
    w.idle = true;
    run(&mut pet, &w, 25.0);
    assert_eq!(pet.act, Act::Sleep);
    assert!((pet.x - 900.0).abs() < 8.0, "on the bed, at {}", pet.x);
    // Tired, the same
    let mut pet = Pet::new(Species::Fox, 1500.0, 1200.0, Chance::new(13));
    pet.energy = 0.1;
    let w = World { idle: false, ..w };
    run(&mut pet, &w, 30.0);
    assert!((pet.x - 900.0).abs() < 8.0 && matches!(pet.act, Act::Lie | Act::Sleep), "{:?} at {}", pet.act, pet.x);
}

#[test]
fn naps_beside_a_sleeping_friend() {
    let mut w = world();
    w.friends = vec![Friend { x: 1300.0, act: Act::Sleep, facing: 1.0, species: Species::Cat }];
    // Over enough tries one of its choices is the nap together
    let napped = (0..40).any(|seed| {
        let mut pet = Pet::new(Species::Cat, 700.0, 1200.0, Chance::new(seed));
        run(&mut pet, &w, 40.0);
        pet.act == Act::Sleep && (pet.x - 1300.0).abs() < 60.0
    });
    assert!(napped);
}

#[test]
fn a_calm_pet_draws_the_same_picture_between_steps() {
    let theme = Theme::new(&crate::config::Config::default());
    let coat = draw::coat(Species::Cat, "", &theme);
    let mut pet = Pet::new(Species::Cat, 700.0, 1200.0, Chance::new(14));
    pet.act = Act::Loaf;
    pet.left = 100.0;
    let w = world();
    // Settled into the pose, then a fiftieth of a second apart (within one of six steps); no
    // blink meanwhile (a blink is a real change, and is drawn)
    run(&mut pet, &w, 3.0);
    pet.blink = 100.0;
    pet.next_gesture = 100.0;
    pet.doing = None;
    run(&mut pet, &w, 1.0);
    let hash = |pet: &Pet| pet.draw(&theme, &coat, 1.0, 1200.0).content_hash(1.0);
    let mut same = 0;
    for _ in 0..30 {
        let before = hash(&pet);
        pet.step(0.02, &w);
        if hash(&pet) == before {
            same += 1;
        }
    }
    assert!(same >= 20, "only {same} of 30 frames repeated");
}

fn run(pet: &mut Pet, world: &World, seconds: f32) -> Vec<Event> {
    let mut events = Vec::new();
    for _ in 0..(seconds * 30.0) as usize {
        events.extend(pet.step(1.0 / 30.0, world));
    }
    events
}

#[test]
fn sleeps_while_you_are_away_and_wakes_with_a_stretch() {
    for species in Species::ALL {
        let mut pet = Pet::new(species, 900.0, 1200.0, Chance::new(1));
        let mut w = world();
        w.idle = true;
        run(&mut pet, &w, 25.0);
        assert_eq!(pet.act, Act::Sleep, "{species:?}");
        assert!(pet.y == w.floor || Some(pet.y) == w.perch, "{species:?} sleeps on the floor or a perch, not at {}", pet.y);
        w.idle = false;
        run(&mut pet, &w, 0.1);
        if species.grounded() {
            assert_eq!(pet.act, Act::Stretch, "{species:?} wakes with a stretch");
            let said = run(&mut pet, &w, 4.0);
            assert!(said.iter().any(|e| matches!(e, Event::Say(..))), "and says hello");
        } else {
            assert_ne!(pet.act, Act::Sleep);
        }
    }
}

#[test]
fn stalks_and_pounces_on_the_pointer() {
    let mut pet = Pet::new(Species::Cat, 1400.0, 1200.0, Chance::new(3));
    let mut w = world();
    w.pointer = Some((1480.0, 1160.0));
    let mut crouched = false;
    let mut leapt = false;
    for _ in 0..150 {
        pet.step(1.0 / 30.0, &w);
        crouched |= pet.act == Act::Crouch;
        leapt |= pet.y < w.floor - 5.0;
    }
    assert!(crouched && leapt, "crouched {crouched}, leapt {leapt}");
    // Far off it follows; much further, it doesn't notice
    let mut pet = Pet::new(Species::Cat, 1000.0, 1200.0, Chance::new(3));
    w.pointer = Some((1400.0, 600.0));
    run(&mut pet, &w, 4.0);
    assert!((pet.x - 1400.0).abs() < 120.0, "followed to {}", pet.x);
    let mut far = Pet::new(Species::Cat, 100.0, 1200.0, Chance::new(3));
    far.step(0.03, &w);
    assert_ne!(far.act, Act::Run);
}

#[test]
fn eats_from_the_bowl_and_bats_the_ball() {
    let mut pet = Pet::new(Species::Cat, 600.0, 1200.0, Chance::new(5));
    pet.hunger = 0.8;
    let mut w = world();
    w.bowl = Some(900.0);
    let events = run(&mut pet, &w, 20.0);
    assert!(events.contains(&Event::Ate), "ate");
    assert!(pet.hunger < 0.01, "full: {}", pet.hunger);
    w.bowl = None;
    w.ball = Some((pet.x + 120.0, 0.0));
    let events = run(&mut pet, &w, 6.0);
    assert!(events.iter().any(|e| matches!(e, Event::Kick(_))), "batted the ball");
}

#[test]
fn purrs_when_petted_and_complains_when_dropped_from_high() {
    let mut pet = Pet::new(Species::Cat, 600.0, 1200.0, Chance::new(6));
    let w = world();
    run(&mut pet, &w, 4.0);
    pet.petted();
    let said = run(&mut pet, &w, 0.1);
    assert!(pet.purr > 0.0);
    let _ = said;
    pet.hush = 0.0;
    pet.grab(600.0, 1150.0);
    pet.carry(700.0, 500.0, &w);
    assert_eq!(pet.act, Act::Held);
    pet.hush = 0.0;
    pet.drop_down(&w);
    let events = run(&mut pet, &w, 2.0);
    assert_eq!(pet.y, w.floor, "landed");
    assert!(events.iter().any(|e| matches!(e, Event::Say(Voice::Complain, _))), "complained: {events:?}");
}

#[test]
fn stays_on_the_screen_and_speaks_now_and_then() {
    for species in Species::ALL {
        let mut pet = Pet::new(species, 960.0, 1200.0, Chance::new(9));
        let mut w = world();
        let mut said = 0;
        for i in 0..30 * 600 {
            w.busy = if i % 3000 < 900 { 0.9 } else { 0.1 };
            w.beat = (i % 2000 < 600).then_some(0.8);
            said += pet.step(1.0 / 30.0, &w).iter().filter(|e| matches!(e, Event::Say(..))).count();
            assert!(pet.x >= 40.0 && pet.x <= 1880.0 && pet.y >= 40.0 && pet.y <= w.floor, "{species:?} at {}, {}", pet.x, pet.y);
        }
        // Ten minutes: a few times, not a chatterbox
        assert!((1..=12).contains(&said), "{species:?} spoke {said} times");
    }
}

/// What a frame costs: a step, its picture, painted (run with --ignored --nocapture).
#[test]
#[ignore]
fn frame_cost() {
    let theme = Theme::new(&crate::config::Config::default());
    let mut painter = crate::render::Painter::new("Google Sans Flex", "outline");
    for species in Species::ALL {
        let coat = draw::coat(species, "", &theme);
        let mut pet = Pet::new(species, 900.0, 1200.0, Chance::new(2));
        let mut w = world();
        w.pointer = Some((1300.0, 600.0));
        let frames = 300;
        let (mut stepping, mut building, mut painting) = (std::time::Duration::ZERO, std::time::Duration::ZERO, std::time::Duration::ZERO);
        let mut shapes = 0;
        for _ in 0..frames {
            let t = std::time::Instant::now();
            pet.step(1.0 / 30.0, &w);
            stepping += t.elapsed();
            let t = std::time::Instant::now();
            let piece = pet.draw(&theme, &coat, 1.0, 1200.0);
            building += t.elapsed();
            shapes += piece.prims.len();
            let mut canvas = tiny_skia::Pixmap::new(W as u32, H as u32).unwrap();
            let t = std::time::Instant::now();
            painter.draw(&mut canvas, &theme, &piece.prims, 0.0, 0.0, 1.0);
            painting += t.elapsed();
        }
        println!("{species:?}: step {:?}, build {:?}, paint {:?} a frame; {} shapes", stepping / frames, building / frames, painting / frames, shapes / frames as usize);
    }
}

#[test]
fn draws_every_pose_in_every_coat() {
    let theme = Theme::new(&crate::config::Config::default());
    for species in Species::ALL {
        for name in draw::coats(species) {
            let coat = draw::coat(species, name, &theme);
            let mut pet = Pet::new(species, 500.0, 1200.0, Chance::new(4));
            for act in [Act::Stand, Act::Walk, Act::Run, Act::Sit, Act::Loaf, Act::Lie, Act::Sleep, Act::Groom, Act::Stretch, Act::Yawn, Act::Crouch, Act::Pounce, Act::Bat, Act::Eat, Act::Held, Act::Fly, Act::Hop, Act::Peck] {
                pet.act = act;
                pet.rig = pose(species, act, 0.3, 1.0, None);
                let piece = pet.draw(&theme, &coat, 1.0, 1200.0);
                assert!(piece.prims.len() > 8, "{species:?} {name} {act:?}");
            }
        }
    }
    assert_eq!(Species::from_name("Fox"), Some(Species::Fox));
    assert_eq!(Species::from_name("none"), None);
    assert_eq!(Species::from_name("Panda"), Some(Species::Panda));
    assert_eq!(Species::Bird.next(), Species::Panda);
    assert_eq!(Species::Lion.next(), Species::Cat);
}

#[test]
fn snow_builds_up_on_a_still_pet_and_it_shakes_it_off() {
    let w = World { weather: Weather { snow: 1.0, ..Weather::default() }, ..world() };
    let mut pet = Pet::new(Species::Cat, 500.0, w.floor, Chance::new(31));
    pet.act = Act::Loaf;
    pet.left = 1000.0;
    let mut most = 0.0f32;
    let mut shook = None;
    for _ in 0..(90.0 / 0.05) as usize {
        let events = pet.step(0.05, &w);
        most = most.max(pet.snowy);
        if let Some(Event::Shake { water, amount }) = events.into_iter().find(|e| matches!(e, Event::Shake { .. })) {
            shook = Some((water, amount));
            break;
        }
    }
    let (water, amount) = shook.expect("it shook the snow off");
    assert!(!water && amount > 0.7 && most > 0.7, "{amount} {most}");
    assert_eq!(pet.snowy, 0.0);
    // And the snow on it is drawn
    let theme = Theme::new(&crate::config::Config::default());
    let coat = draw::coat(Species::Cat, "", &theme);
    pet.snowy = 0.8;
    let snowy = pet.draw(&theme, &coat, 1.0, w.floor).prims.len();
    pet.snowy = 0.0;
    assert!(snowy > pet.draw(&theme, &coat, 1.0, w.floor).prims.len());
}

#[test]
fn leaps_at_a_leaf_coming_down_and_snaps_at_it() {
    let w = World { weather: Weather { prey: Some((560.0, 1160.0)), ..Weather::default() }, ..world() };
    let mut pet = Pet::new(Species::Cat, 500.0, w.floor, Chance::new(32));
    pet.act = Act::Sit;
    pet.left = 1000.0;
    pet.energy = 0.9;
    let mut snaps = Vec::new();
    let mut acts = Vec::new();
    for _ in 0..3000 {
        acts.push(pet.act);
        for e in pet.step(0.033, &w) {
            if let Event::Snap(x, y) = e {
                snaps.push((x, y));
            }
        }
        if !snaps.is_empty() && pet.act != Act::Pounce {
            break;
        }
    }
    assert!(acts.contains(&Act::Crouch) && acts.contains(&Act::Pounce), "{acts:?}");
    // Up toward it, and forward
    assert!(snaps.iter().any(|&(x, y)| x > 520.0 && y < w.floor - 40.0), "{snaps:?}");
}

#[test]
fn a_snowball_makes_it_jump_and_shake() {
    let w = world();
    let mut pet = Pet::new(Species::Fox, 500.0, w.floor, Chance::new(33));
    pet.act = Act::Sit;
    pet.left = 1000.0;
    pet.hit();
    assert_eq!(pet.act, Act::Fall);
    assert!(pet.snowy > 0.4);
    let events = run(&mut pet, &w, 3.0);
    // (It complained at once: the words are out with the next moment's events)
    assert!(events.iter().any(|e| matches!(e, Event::Say(..))), "{events:?}");
    assert!(events.iter().any(|e| matches!(e, Event::Shake { water: false, .. })), "{events:?}");
    assert_eq!(pet.y, w.floor);
}

#[test]
fn cats_hunker_down_in_the_rain_and_tigers_go_on() {
    let w = World { weather: Weather { rain: 1.0, ..Weather::default() }, ..world() };
    let loafing = |species: Species| {
        let mut pet = Pet::new(species, 900.0, w.floor, Chance::new(34));
        let mut seconds = 0;
        for _ in 0..240 {
            pet.step(0.5, &w);
            if pet.act == Act::Loaf {
                seconds += 1;
            }
        }
        seconds
    };
    let (cat, tiger) = (loafing(Species::Cat), loafing(Species::Tiger));
    assert!(cat > tiger * 2 && cat > 100, "cat {cat}, tiger {tiger}");
    // Its ears down out there, and it shakes the water off now and then
    let mut pet = Pet::new(Species::Cat, 900.0, w.floor, Chance::new(35));
    let events = run(&mut pet, &w, 70.0);
    assert!(pet.rig.ears < 0.5 || pet.alert > 0.0, "ears {}", pet.rig.ears);
    assert!(events.iter().any(|e| matches!(e, Event::Shake { water: true, .. })), "{events:?}");
}

#[test]
fn it_stands_on_the_drift() {
    // (The app lowers its floor by the snow under it; the pet keeps to whatever floor it's given)
    let w = World { floor: 1170.0, ..world() };
    let mut pet = Pet::new(Species::Cat, 500.0, 1200.0, Chance::new(36));
    run(&mut pet, &w, 2.0);
    assert!(pet.y <= 1170.0);
}
