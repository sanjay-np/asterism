//! A pretend pointer for a nested compositor, to try what needs real hands (hovering the dock's
//! edge, the bar coming out) without touching the real session's pointer. It speaks
//! wlr-virtual-pointer, which niri offers, so run it against the nested niri only:
//!
//!   WAYLAND_DISPLAY=wayland-2 cargo run --example pointer -- move 960 1199 wait 800 move 960 600
//!
//! Steps: `move X Y` (logical pixels on the first output), `glide X Y MS` (there in small steps),
//! `wait MS`, `nudge DX DY` (relative motion), `click` (left), `rclick` (right), `press`, `release`. A first `flip` mirrors y, for an output that
//! is flipped (nested niri's winit output is: `niri msg outputs` says so under Transform).

use smithay_client_toolkit::reexports::client::{
    Connection, Dispatch, QueueHandle,
    globals::{GlobalListContents, registry_queue_init},
    protocol::{wl_output, wl_registry, wl_seat},
};
use smithay_client_toolkit::reexports::protocols_wlr::virtual_pointer::v1::client::{zwlr_virtual_pointer_manager_v1 as manager, zwlr_virtual_pointer_v1 as vp};
use std::time::{Duration, Instant};

struct State {
    size: (i32, i32),
}

impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for State {
    fn event(_: &mut Self, _: &wl_registry::WlRegistry, _: wl_registry::Event, _: &GlobalListContents, _: &Connection, _: &QueueHandle<Self>) {}
}
impl Dispatch<wl_seat::WlSeat, ()> for State {
    fn event(_: &mut Self, _: &wl_seat::WlSeat, _: wl_seat::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
}
impl Dispatch<wl_output::WlOutput, ()> for State {
    fn event(state: &mut Self, _: &wl_output::WlOutput, event: wl_output::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        if let wl_output::Event::Mode { width, height, .. } = event {
            state.size = (width, height);
        }
    }
}
impl Dispatch<manager::ZwlrVirtualPointerManagerV1, ()> for State {
    fn event(_: &mut Self, _: &manager::ZwlrVirtualPointerManagerV1, _: manager::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
}
impl Dispatch<vp::ZwlrVirtualPointerV1, ()> for State {
    fn event(_: &mut Self, _: &vp::ZwlrVirtualPointerV1, _: vp::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
}

const BTN_LEFT: u32 = 0x110;
const BTN_RIGHT: u32 = 0x111;

fn main() {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let flip = args.first().is_some_and(|a| a == "flip");
    if flip {
        args.remove(0);
    }
    let conn = Connection::connect_to_env().expect("no Wayland display");
    let (globals, mut queue) = registry_queue_init::<State>(&conn).expect("registry");
    let qh = queue.handle();
    let seat: wl_seat::WlSeat = globals.bind(&qh, 1..=7, ()).expect("no seat");
    let output: wl_output::WlOutput = globals.bind(&qh, 1..=4, ()).expect("no output");
    let manager: manager::ZwlrVirtualPointerManagerV1 = globals.bind(&qh, 1..=2, ()).expect("no virtual pointer here");
    let mut state = State { size: (0, 0) };
    queue.roundtrip(&mut state).unwrap();
    let pointer = manager.create_virtual_pointer_with_output(Some(&seat), Some(&output), &qh, ());
    let (w, h) = (state.size.0.max(1) as u32, state.size.1.max(1) as u32);
    let start = Instant::now();
    let now = || start.elapsed().as_millis() as u32;
    let mut at = (0.0f64, 0.0f64);
    let mut i = 0;
    let num = |i: usize| args.get(i).and_then(|a| a.parse::<f64>().ok()).unwrap_or(0.0);
    let to = |p: &vp::ZwlrVirtualPointerV1, x: f64, y: f64| {
        let y = if flip { h as f64 - 1.0 - y } else { y };
        p.motion_absolute(now(), x.clamp(0.0, w as f64 - 1.0) as u32, y.clamp(0.0, h as f64 - 1.0) as u32, w, h);
        p.frame();
    };
    while i < args.len() {
        // When each step goes, to line up with the shell's log
        let clock = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
        eprintln!("{:02}:{:02}.{:03} {}", clock.as_secs() / 60 % 60, clock.as_secs() % 60, clock.subsec_millis(), args[i]);
        match args[i].as_str() {
            "move" => {
                at = (num(i + 1), num(i + 2));
                to(&pointer, at.0, at.1);
                i += 3;
            }
            "glide" => {
                let (x, y, ms) = (num(i + 1), num(i + 2), num(i + 3).max(16.0));
                let steps = (ms / 16.0).ceil() as u32;
                for s in 1..=steps {
                    let k = s as f64 / steps as f64;
                    to(&pointer, at.0 + (x - at.0) * k, at.1 + (y - at.1) * k);
                    conn.flush().unwrap();
                    std::thread::sleep(Duration::from_millis(16));
                }
                at = (x, y);
                i += 4;
            }
            // Relative motion: what a push against an edge looks like, the cursor staying put
            // while the hand goes on. niri doesn't flip it with the output: down is a positive DY.
            "nudge" => {
                pointer.motion(now(), num(i + 1), num(i + 2));
                pointer.frame();
                i += 3;
            }
            "wait" => {
                conn.flush().unwrap();
                std::thread::sleep(Duration::from_millis(num(i + 1) as u64));
                i += 2;
            }
            "press" | "release" | "click" => {
                let word = args[i].as_str();
                if word != "release" {
                    pointer.button(now(), BTN_LEFT, smithay_client_toolkit::reexports::client::protocol::wl_pointer::ButtonState::Pressed);
                    pointer.frame();
                }
                if word == "click" {
                    conn.flush().unwrap();
                    std::thread::sleep(Duration::from_millis(60));
                }
                if word != "press" {
                    pointer.button(now(), BTN_LEFT, smithay_client_toolkit::reexports::client::protocol::wl_pointer::ButtonState::Released);
                    pointer.frame();
                }
                i += 1;
            }
            "rclick" => {
                use smithay_client_toolkit::reexports::client::protocol::wl_pointer::ButtonState;
                pointer.button(now(), BTN_RIGHT, ButtonState::Pressed);
                pointer.frame();
                conn.flush().unwrap();
                std::thread::sleep(Duration::from_millis(60));
                pointer.button(now(), BTN_RIGHT, ButtonState::Released);
                pointer.frame();
                i += 1;
            }
            other => panic!("unknown step {other}"),
        }
        // Flushed, not a roundtrip: a nested compositor off screen can take a second to answer
        conn.flush().unwrap();
    }
    conn.flush().unwrap();
    pointer.destroy();
    queue.roundtrip(&mut state).unwrap();
}
