//! What the shell does while you're away, and with the lid and the power button: the choices,
//! made from the settings, the battery and what logind is set to. `app/idle.rs` and
//! `app/power.rs` carry them out.

use crate::config::Config;
use crate::model::SystemPower;

/// A step taken after a while without input. Each has its own idle watch, so each comes back
/// undone (dim, off) the moment you touch something.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Dim,
    Lock,
    Off,
    /// The screens off sooner while the lock is up.
    OffLocked,
    Sleep,
}

/// The steps to watch for and their wait in milliseconds, for plugged in or on battery. A step
/// at 0 minutes is left out.
pub fn steps(config: &Config, on_battery: bool) -> Vec<(Step, u32)> {
    let p = &config.power;
    let minutes = if on_battery {
        [(Step::Dim, p.dim_battery), (Step::Lock, config.lock.idle_battery), (Step::Off, p.off_battery), (Step::OffLocked, p.off_locked), (Step::Sleep, p.suspend_battery)]
    } else {
        [(Step::Dim, p.dim), (Step::Lock, config.lock.idle), (Step::Off, p.off), (Step::OffLocked, p.off_locked), (Step::Sleep, p.suspend)]
    };
    minutes.into_iter().filter(|(_, m)| *m > 0).map(|(step, m)| (step, m.saturating_mul(60_000))).collect()
}

/// What the lid or the power button does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    /// Left to logind: the shell doesn't hold the key.
    System,
    /// The session menu (lock, log out, restart, shut down).
    Menu,
    Sleep,
    Hibernate,
    PowerOff,
    Lock,
    Nothing,
}

impl Act {
    /// The config's word (unknown ones leave it to the system).
    pub fn of(word: &str) -> Act {
        match word.trim().to_ascii_lowercase().as_str() {
            "menu" | "session" => Act::Menu,
            "suspend" | "sleep" => Act::Sleep,
            "hibernate" => Act::Hibernate,
            "poweroff" | "power-off" | "shutdown" => Act::PowerOff,
            "lock" => Act::Lock,
            "nothing" | "ignore" => Act::Nothing,
            _ => Act::System,
        }
    }

    /// What logind does for one of its words (HandleLidSwitch=…), as near as the shell can do it.
    pub fn of_logind(word: &str) -> Act {
        match word.trim() {
            "suspend" | "suspend-then-hibernate" | "hybrid-sleep" | "sleep" => Act::Sleep,
            "hibernate" => Act::Hibernate,
            "poweroff" | "halt" | "reboot" | "kexec" => Act::PowerOff,
            "lock" => Act::Lock,
            _ => Act::Nothing,
        }
    }

    /// A short name, for Settings.
    pub fn name(self) -> &'static str {
        match self {
            Act::System => "As the system does",
            Act::Menu => "Session menu",
            Act::Sleep => "Sleep",
            Act::Hibernate => "Hibernate",
            Act::PowerOff => "Shut down",
            Act::Lock => "Lock",
            Act::Nothing => "Nothing",
        }
    }
}

/// The lid's setting that applies now: with another screen, else plugged in ("same" or empty:
/// as on battery), else on battery.
pub fn lid_word(config: &Config, on_battery: bool, docked: bool) -> &str {
    let p = &config.power;
    if docked {
        &p.lid_docked
    } else if !on_battery && !matches!(p.lid_plugged.trim(), "" | "same") {
        &p.lid_plugged
    } else {
        &p.lid
    }
}

/// What closing the lid does now. "system" is logind's own choice for the case, which the shell
/// does itself when it holds the lid for another case.
pub fn lid_act(config: &Config, system: &SystemPower, on_battery: bool, docked: bool) -> Act {
    match Act::of(lid_word(config, on_battery, docked)) {
        Act::System => {
            let word = if docked {
                &system.lid_docked
            } else if !on_battery && !system.lid_plugged.is_empty() {
                &system.lid_plugged
            } else {
                &system.lid
            };
            Act::of_logind(word)
        }
        // The session menu would open on a closed screen
        Act::Menu => Act::Lock,
        act => act,
    }
}

/// Whether the shell holds the lid from logind: when any case is set to something of its own.
pub fn takes_lid(config: &Config) -> bool {
    let p = &config.power;
    let plugged = if matches!(p.lid_plugged.trim(), "" | "same") { &p.lid } else { &p.lid_plugged };
    [&p.lid, plugged, &p.lid_docked].into_iter().any(|w| Act::of(w) != Act::System)
}

/// Whether the shell holds the power button from logind.
pub fn takes_button(config: &Config) -> bool {
    Act::of(&config.power.button) != Act::System
}

/// The backlit screen's connector, from the backlight's place in sysfs
/// (…/drm/card1/card1-eDP-1/amdgpu_bl1 → eDP-1).
pub fn backlight_output(path: &std::path::Path) -> Option<String> {
    path.components().rev().filter_map(|c| c.as_os_str().to_str()).find_map(|part| {
        let rest = part.strip_prefix("card")?;
        let (number, connector) = rest.split_once('-')?;
        (number.chars().all(|c| c.is_ascii_digit()) && !connector.is_empty()).then(|| connector.to_string())
    })
}

/// Whether an output has the backlight: its connector when known, else the usual names of a
/// laptop's own panel.
pub fn backlit(output: &str, backlight: &str) -> bool {
    if !backlight.is_empty() {
        return output == backlight;
    }
    ["eDP", "LVDS", "DSI"].iter().any(|p| output.starts_with(p))
}

/// How dark the veil over a screen with no backlight is, for a dim level in percent: about as
/// dark as the backlit one looks, never black.
pub fn veil_alpha(level: u32) -> f32 {
    (1.0 - level.min(100) as f32 / 100.0) * 0.85
}

/// Something worth saying about the battery.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BatteryNews {
    Low,
    Critical,
    Full,
    /// The last word no longer holds (plugged in after a warning, unplugged after "full"):
    /// take it back.
    Withdraw,
}

/// What has been said about the battery, so each thing is said once. Warnings go by the level
/// itself, not by a step across the line between two readings: those missed a battery already
/// low when the shell started, unplugged when low, or lower after a sleep.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BatteryWatch {
    /// 0 nothing, 1 low, 2 critical: said since it was last plugged in.
    warned: u8,
    /// "Full" was said (or it was full when we came), until it has run down a little.
    full: bool,
    /// A note of ours may still be up.
    shown: bool,
}

/// How far below the "full" line it must run before reaching it again is news again.
const FULL_AGAIN: f32 = 5.0;

impl BatteryWatch {
    /// What a new reading brings, given the last one and the lines in percent (0 = never).
    pub fn news(&mut self, old: &crate::model::Battery, now: &crate::model::Battery, low: u32, critical: u32, full: u32) -> Vec<BatteryNews> {
        let mut news = Vec::new();
        if !now.present {
            return news;
        }
        // Whole percent, as the bar shows it (15 % read back as a fraction is 15.000001)
        let level = (now.level * 100.0).round();
        let draining = |b: &crate::model::Battery| b.on_battery && !b.charging;
        // Plugged in or out: whatever was said is out of date
        if old.present && draining(old) != draining(now) && self.shown {
            self.shown = false;
            news.push(BatteryNews::Withdraw);
        }
        if full == 0 || level < full as f32 - FULL_AGAIN {
            self.full = false;
        }
        if draining(now) {
            let under = |line: u32| line > 0 && level <= line as f32;
            if under(critical) && self.warned < 2 {
                self.warned = 2;
                self.shown = true;
                news.push(BatteryNews::Critical);
            } else if under(low) && self.warned < 1 {
                self.warned = 1;
                self.shown = true;
                news.push(BatteryNews::Low);
            }
        } else {
            self.warned = 0;
            // Full on the charger; a battery full before the shell came isn't news
            let topped = full > 0 && (now.full || level >= full as f32);
            if topped && !self.full {
                self.full = true;
                if old.present {
                    self.shown = true;
                    news.push(BatteryNews::Full);
                }
            }
        }
        news
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reading(level: f32, plugged: bool) -> crate::model::Battery {
        crate::model::Battery { present: true, level: level / 100.0, charging: plugged && level < 100.0, on_battery: !plugged, full: plugged && level >= 100.0, ..Default::default() }
    }

    /// Feeds readings in turn, collecting what each brought.
    fn run(watch: &mut BatteryWatch, readings: &[(f32, bool)]) -> Vec<Vec<BatteryNews>> {
        let mut last = crate::model::Battery::default();
        readings
            .iter()
            .map(|&(level, plugged)| {
                let now = reading(level, plugged);
                let news = watch.news(&last, &now, 15, 5, 100);
                last = now;
                news
            })
            .collect()
    }

    #[test]
    fn warns_of_a_low_battery_once_whatever_the_level_was() {
        use BatteryNews::*;
        // Already low when the shell starts: said at once, not again as it drains
        let mut watch = BatteryWatch::default();
        assert_eq!(run(&mut watch, &[(12.0, false), (11.0, false), (10.0, false)]), vec![vec![Low], vec![], vec![]]);
        // Straight past both lines (after a sleep): the urgent one only, then nothing more
        let mut watch = BatteryWatch::default();
        assert_eq!(run(&mut watch, &[(40.0, false), (4.0, false), (3.0, false)]), vec![vec![], vec![Critical], vec![]]);
        // Low, then critical
        let mut watch = BatteryWatch::default();
        assert_eq!(run(&mut watch, &[(16.0, false), (15.0, false), (6.0, false), (5.0, false)]), vec![vec![], vec![Low], vec![], vec![Critical]]);
        // Plugged in takes the warning back; unplugged while still low says it again
        let mut watch = BatteryWatch::default();
        assert_eq!(run(&mut watch, &[(10.0, false), (10.0, true), (11.0, false)]), vec![vec![Low], vec![Withdraw], vec![Low]]);
        // Lines at 0 say nothing
        let mut watch = BatteryWatch::default();
        assert!(watch.news(&reading(50.0, false), &reading(2.0, false), 0, 0, 0).is_empty());
    }

    #[test]
    fn says_when_the_battery_is_full() {
        use BatteryNews::*;
        // Charged to full on the charger
        let mut watch = BatteryWatch::default();
        assert_eq!(run(&mut watch, &[(97.0, true), (99.0, true), (100.0, true), (100.0, true)]), vec![vec![], vec![], vec![Full], vec![]]);
        // Full when the shell started: not news; unplugged and back in at once: not again
        let mut watch = BatteryWatch::default();
        assert_eq!(run(&mut watch, &[(100.0, true), (99.0, false), (99.0, true), (100.0, true)]), vec![vec![], vec![], vec![], vec![]]);
        // Said, then unplugged: taken back; run down and charged again: said again
        let mut watch = BatteryWatch::default();
        assert_eq!(run(&mut watch, &[(98.0, true), (100.0, true), (99.0, false), (80.0, false), (90.0, true), (100.0, true)]), vec![vec![], vec![Full], vec![Withdraw], vec![], vec![], vec![Full]]);
        // A charge limit: "full" at the line the user set
        let mut watch = BatteryWatch::default();
        let (a, b) = (reading(78.0, true), reading(80.0, true));
        assert!(watch.news(&crate::model::Battery::default(), &a, 15, 5, 80).is_empty());
        assert_eq!(watch.news(&a, &b, 15, 5, 80), vec![Full]);
        // No battery, nothing
        let mut watch = BatteryWatch::default();
        assert!(watch.news(&a, &crate::model::Battery::default(), 15, 5, 100).is_empty());
    }

    fn system() -> SystemPower {
        SystemPower { lid: "suspend".into(), lid_plugged: String::new(), lid_docked: "ignore".into(), button: "poweroff".into(), hibernate: false }
    }

    #[test]
    fn steps_follow_the_battery_and_leave_out_zeroes() {
        let mut c = Config::default();
        let plugged = steps(&c, false);
        assert_eq!(plugged, [(Step::Dim, 300_000), (Step::Lock, 600_000), (Step::Off, 900_000), (Step::OffLocked, 60_000), (Step::Sleep, 1_800_000)]);
        let battery = steps(&c, true);
        assert_eq!(battery[0], (Step::Dim, 120_000));
        assert_eq!(battery[1], (Step::Lock, 300_000));
        c.power.suspend = 0;
        c.lock.idle = 0;
        let kinds: Vec<Step> = steps(&c, false).into_iter().map(|(s, _)| s).collect();
        assert_eq!(kinds, [Step::Dim, Step::Off, Step::OffLocked]);
    }

    #[test]
    fn the_lid_takes_the_setting_for_the_case() {
        let mut c = Config::default();
        assert!(!takes_lid(&c));
        // All "system": logind's own words
        assert_eq!(lid_act(&c, &system(), true, false), Act::Sleep);
        assert_eq!(lid_act(&c, &system(), false, false), Act::Sleep);
        assert_eq!(lid_act(&c, &system(), false, true), Act::Nothing);
        c.power.lid = "lock".into();
        assert!(takes_lid(&c));
        // Plugged in is "same": as on battery
        assert_eq!(lid_act(&c, &system(), false, false), Act::Lock);
        c.power.lid_plugged = "nothing".into();
        assert_eq!(lid_act(&c, &system(), false, false), Act::Nothing);
        assert_eq!(lid_act(&c, &system(), true, false), Act::Lock);
        // Docked stays logind's
        assert_eq!(lid_act(&c, &system(), true, true), Act::Nothing);
        c.power.lid_docked = "menu".into();
        assert_eq!(lid_act(&c, &system(), true, true), Act::Lock);
    }

    #[test]
    fn the_button_is_held_only_for_a_choice_of_its_own() {
        let mut c = Config::default();
        assert!(!takes_button(&c));
        c.power.button = "menu".into();
        assert!(takes_button(&c));
        assert_eq!(Act::of("poweroff"), Act::PowerOff);
        assert_eq!(Act::of("whatever"), Act::System);
    }

    #[test]
    fn finds_the_backlit_screen() {
        let path = std::path::Path::new("/sys/devices/pci0000:00/0000:00:08.1/0000:03:00.0/drm/card1/card1-eDP-1/amdgpu_bl1");
        assert_eq!(backlight_output(path).as_deref(), Some("eDP-1"));
        assert_eq!(backlight_output(std::path::Path::new("/sys/devices/platform/acpi_video0")), None);
        assert!(backlit("eDP-1", "eDP-1"));
        assert!(!backlit("HDMI-A-1", "eDP-1"));
        assert!(backlit("eDP-1", ""));
        assert!(!backlit("DP-2", ""));
        assert!(veil_alpha(30) > 0.5 && veil_alpha(30) < 0.7);
        assert!(veil_alpha(0) < 1.0);
    }
}
