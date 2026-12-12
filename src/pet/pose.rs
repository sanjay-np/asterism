//! The pose for each act, in the animal's coordinates, moving with its stride and the clock.

use super::*;

/// The pose for what it's doing (in the animal's coordinates; see `draw::Rig`), moving with its
/// stride and the clock.
pub(super) fn pose(species: Species, act: Act, stride: f32, clock: f32, beat: Option<f32>) -> Rig {
    let tau = std::f32::consts::TAU;
    let pi = std::f32::consts::PI;
    if species == Species::Bird {
        let mut r = Rig {
            hip: (0.0, -9.0),
            shoulder: (0.0, -9.0),
            head: (6.5, -16.0),
            tilt: 0.0,
            feet: [(-1.5, 0.0), (1.5, 0.0), (0.0, 0.0), (0.0, 0.0)],
            tail: pi + 0.35,
            curl: 0.0,
            sway: 0.0,
            ears: 1.0,
            eyes: 1.0,
            mouth: 0.0,
            tuck: 0.0,
            ball: 0.0,
            wing: 0.0,
        };
        match act {
            Act::Fly | Act::Held => {
                r.hip = (0.0, -16.0);
                r.head = (8.0, -21.0);
                r.wing = 1.0;
                r.tail = pi + 0.1;
            }
            Act::Peck | Act::Eat => {
                let bob = (clock * 9.0).sin().max(0.0);
                r.head = (8.0, -11.0 + 7.0 * bob);
                r.tilt = 0.5 + 0.4 * bob;
                r.tail = pi + 0.6;
            }
            Act::Groom => {
                r.head = (3.0, -14.0);
                r.tilt = 0.9 + 0.2 * (clock * 7.0).sin();
            }
            Act::Sleep => {
                r.hip = (0.0, -8.0);
                r.head = (4.5, -13.0);
                r.eyes = 0.0;
                r.ball = 1.0;
                r.tail = pi + 0.45;
            }
            Act::Hop => {
                r.feet = [(-1.5, -2.0), (1.5, -2.0), (0.0, 0.0), (0.0, 0.0)];
            }
            _ => {
                // Perched: the head turning now and then, bobbing to music
                r.head.1 += beat.map_or(0.0, |b| -b * 2.5 * (clock * 8.0).sin().abs());
                r.tilt = 0.15 * (clock * 0.7).sin();
            }
        }
        return r;
    }

    // The cat's (and the fox's) standing pose, and the rest from it
    let mut r = Rig {
        hip: (-15.0, -19.0),
        shoulder: (14.0, -20.0),
        head: (26.0, -31.0),
        tilt: 0.0,
        feet: [(16.0, 0.0), (11.0, 0.0), (-12.0, 0.0), (-17.0, 0.0)],
        tail: -2.35,
        curl: 0.16,
        sway: 0.25,
        ears: 0.85,
        eyes: 1.0,
        mouth: 0.0,
        tuck: 0.0,
        ball: 0.0,
        wing: 0.0,
    };
    let gait = |r: &mut Rig, reach: f32, lift: f32| {
        // Each foot round its own part of the stride: hind and front of a side half a stride
        // apart, the two sides a quarter
        let bases = [r.feet[0].0, r.feet[1].0, r.feet[2].0, r.feet[3].0];
        for (i, offset) in [0.25f32, 0.75, 0.0, 0.5].iter().enumerate() {
            let u = (stride + offset).fract();
            let (x, y) = if u < 0.38 {
                let k = u / 0.38;
                (bases[i] - reach + 2.0 * reach * k, -lift * (pi * k).sin())
            } else {
                let k = (u - 0.38) / 0.62;
                (bases[i] + reach - 2.0 * reach * k, 0.0)
            };
            r.feet[i] = (x, y);
        }
    };
    match act {
        Act::Stand => {
            r.head.1 += (clock * 0.8).sin() * 0.6;
            r.tilt = 0.08 * (clock * 0.5).sin();
        }
        Act::Walk => {
            gait(&mut r, 6.5, 3.5);
            let bob = (stride * tau * 2.0).sin();
            // The body rises and falls; the head, a little behind, rides it more steadily
            r.hip.1 += bob * 0.7;
            r.shoulder.1 += bob * 0.6;
            r.head.1 += (stride * tau * 2.0 - 0.6).sin() * 0.35;
            r.tail = -2.15;
            r.curl = 0.2;
        }
        Act::Run => {
            gait(&mut r, 11.0, 6.0);
            let flex = (stride * tau).sin();
            r.hip = (-16.0 - flex * 3.0, -18.0 + flex.abs() * 1.5);
            r.shoulder = (16.0 + flex * 3.0, -18.0 + flex.abs() * 1.5);
            r.head = (29.0 + flex * 2.0, -27.0);
            r.tail = pi + 0.25;
            r.curl = 0.0;
            r.sway = 0.1;
            r.ears = 0.6;
        }
        Act::Sit => {
            r.hip = (-7.0, -10.0);
            r.shoulder = (5.0, -29.0);
            r.head = (9.0, -42.0 + beat.map_or(0.0, |b| -b * 3.0 * (clock * 8.0).sin().abs()));
            r.tilt = beat.map_or(0.0, |b| 0.12 * b * (clock * 4.0).sin());
            r.feet = [(9.0, 0.0), (6.0, 0.0), (-1.0, 0.0), (-4.0, 0.0)];
            r.tuck = 0.5;
            r.tail = pi - 0.05;
            r.curl = -0.2;
            r.sway = 0.35;
        }
        Act::Loaf => {
            r.hip = (-13.0, -10.0);
            r.shoulder = (10.0, -11.0);
            r.head = (21.0, -22.0);
            r.tuck = 1.0;
            r.tail = pi - 0.1;
            r.curl = -0.28;
            r.sway = 0.1;
            r.eyes = 0.75;
        }
        Act::Lie => {
            r.hip = (-14.0, -9.0);
            r.shoulder = (9.0, -9.5);
            r.head = (21.0, -20.0);
            r.feet = [(25.0, 0.0), (21.0, 0.0), (-8.0, 0.0), (-12.0, 0.0)];
            r.tuck = 0.5;
            r.tail = pi - 0.05;
            r.curl = -0.08;
            r.sway = 0.15;
            r.eyes = 0.55;
        }
        Act::Sleep => {
            r.ball = 1.0;
            r.eyes = 0.0;
            r.ears = 0.45;
            r.hip = (-11.0, -10.0);
            r.shoulder = (10.0, -10.0);
            r.head = (15.0, -10.0);
        }
        Act::Groom => {
            // Sitting, licking a raised paw, then washing the face with it
            r.hip = (-7.0, -10.0);
            r.shoulder = (5.0, -29.0);
            r.tuck = 0.5;
            let wash = (clock * 0.5).sin() > 0.0;
            let lick = (clock * 7.0).sin();
            r.feet = [if wash { (14.0, -32.0 + lick * 2.0) } else { (14.0, -24.0) }, (6.0, 0.0), (-1.0, 0.0), (-4.0, 0.0)];
            r.head = if wash { (11.0, -40.0) } else { (12.0, -34.0 + lick) };
            r.tilt = if wash { 0.15 } else { 0.5 };
            r.eyes = 0.3;
            r.tail = pi - 0.05;
            r.curl = -0.2;
        }
        Act::Stretch => {
            r.hip = (-15.0, -22.0);
            r.shoulder = (16.0, -11.0);
            r.head = (29.0, -14.0);
            r.tilt = -0.25;
            r.feet = [(33.0, 0.0), (29.0, 0.0), (-13.0, 0.0), (-18.0, 0.0)];
            r.tail = -1.9;
            r.curl = 0.08;
            r.eyes = 0.3;
            r.ears = 0.6;
        }
        Act::Yawn => {
            r.hip = (-7.0, -10.0);
            r.shoulder = (5.0, -29.0);
            r.head = (8.0, -43.0);
            r.tilt = -0.45;
            r.mouth = 1.0;
            r.eyes = 0.1;
            r.ears = 0.55;
            r.feet = [(9.0, 0.0), (6.0, 0.0), (-1.0, 0.0), (-4.0, 0.0)];
            r.tuck = 0.5;
            r.tail = pi - 0.05;
            r.curl = -0.2;
        }
        Act::Crouch => {
            // Low, eyes wide, the hind end wiggling, the tail tip twitching
            let wiggle = (clock * 20.0).sin();
            r.hip = (-15.0 + wiggle * 1.4, -13.0);
            r.shoulder = (13.0, -9.0);
            r.head = (24.0, -13.0);
            r.feet = [(18.0, 0.0), (14.0, 0.0), (-10.0, 0.0), (-15.0, 0.0)];
            r.tail = pi + 0.05;
            r.curl = 0.0;
            r.sway = 0.6;
            r.ears = 1.0;
        }
        Act::Pounce => {
            r.hip = (-18.0, -22.0);
            r.shoulder = (17.0, -26.0);
            r.head = (28.0, -33.0);
            r.tilt = -0.1;
            r.feet = [(31.0, -22.0), (27.0, -20.0), (-30.0, -14.0), (-27.0, -12.0)];
            r.tail = pi + 0.3;
            r.curl = 0.0;
            r.ears = 1.0;
        }
        Act::Bat => {
            let swipe = (clock * 14.0).sin();
            r.hip = (-10.0, -11.0);
            r.shoulder = (8.0, -22.0);
            r.head = (17.0, -30.0);
            r.tilt = 0.35;
            r.feet = [(22.0 + 6.0 * swipe, -5.0 - 4.0 * swipe.abs()), (9.0, 0.0), (-3.0, 0.0), (-7.0, 0.0)];
            r.tuck = 0.5;
            r.ears = 1.0;
            r.tail = pi;
            r.curl = -0.05;
            r.sway = 0.5;
        }
        Act::Eat => {
            let chew = (clock * 6.0).sin();
            r.head = (27.0, -10.0 + chew * 0.6);
            r.tilt = 0.75;
            r.tail = -2.5;
            r.curl = 0.2;
            r.eyes = 0.6;
        }
        Act::Held | Act::Fall => {
            // Dangling from the scruff, legs hanging, the tail swinging
            let swing = (clock * 2.0).sin();
            r.shoulder = (2.0, -36.0);
            r.hip = (-1.0 + swing * 2.0, -11.0);
            r.head = (6.0, -48.0);
            r.tilt = 0.1;
            let reach = if act == Act::Fall { 3.0 } else { 0.0 };
            r.feet = [(7.0, -16.0 + reach * 4.0), (3.0, -15.0 + reach * 4.0), (1.0 + swing, 7.0 - reach), (-3.0 + swing, 6.0 - reach)];
            r.tail = pi / 2.0 - 0.2 + swing * 0.3;
            r.curl = 0.05;
            r.sway = 0.2;
            r.ears = if act == Act::Fall { 1.0 } else { 0.35 };
        }
        _ => {}
    }
    let carried = matches!(act, Act::Stand | Act::Walk | Act::Eat | Act::Stretch | Act::Groom);
    match species {
        // A fox carries its brush low and straight back, not up in a curl like a cat
        Species::Fox if carried => {
            r.tail = pi - 0.3;
            r.curl = 0.04;
            r.sway = 0.15;
        }
        // The big cats let the tail hang, its end turned up (a lion's tuft, a tiger's tip)
        Species::Tiger | Species::Lion if carried => {
            r.tail = pi - 0.75;
            r.curl = 0.13;
            r.sway = 0.12;
        }
        _ => {}
    }
    // Heavier: the big cats and the panda stand lower on their legs and hold the head lower
    if matches!(species, Species::Panda | Species::Tiger | Species::Lion) && matches!(act, Act::Stand | Act::Walk | Act::Run | Act::Eat) {
        r.head.1 += 3.0;
        r.shoulder.1 += 1.0;
    }
    r
}
