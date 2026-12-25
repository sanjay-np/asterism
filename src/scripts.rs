//! Bar items of your own (`[modules.NAME]`, put in the bar as `custom/NAME`): a command whose
//! output the bar shows, run every so often or kept running, each line it prints the new state.
//! What it prints is plain lines (the words, then the tooltip, then a state) or one line of JSON
//! in Waybar's shape (`{"text", "tooltip", "icon", "class", "percentage"}`), so scripts written
//! for Waybar mostly work as they are.

use serde::Deserialize;

/// One item, as the config describes it.
#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(default)]
pub struct ScriptModule {
    /// Run through `sh -c`.
    pub command: String,
    /// Seconds between runs; 0 runs it once (and again on `asterism msg module NAME`).
    pub every: u64,
    /// The command keeps running, and each line it prints is the new state.
    pub watch: bool,
    /// An icon of the shell's own (like "cloud", "power", "checklist"), shown before the words
    /// unless the output names another.
    pub icon: String,
    /// The tooltip when the output gives none.
    pub label: String,
    /// Commands for clicks and the wheel, run through `sh -c`; the item runs again just after.
    pub left: String,
    pub right: String,
    pub middle: String,
    pub scroll_up: String,
    pub scroll_down: String,
}

impl Default for ScriptModule {
    fn default() -> Self {
        Self { command: String::new(), every: 60, watch: false, icon: String::new(), label: String::new(), left: String::new(), right: String::new(), middle: String::new(), scroll_up: String::new(), scroll_down: String::new() }
    }
}

/// How an item stands, which colours it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum State {
    #[default]
    Normal,
    /// In the accent ("good", "on", "active").
    Good,
    /// In the warning colour ("warning", "critical", "urgent", "bad").
    Warn,
}

/// What a run printed, as the bar shows it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Output {
    pub text: String,
    pub tooltip: String,
    pub icon: String,
    pub state: State,
    /// 0 to 1: drawn as a ring round the icon, like the processor's.
    pub gauge: Option<f32>,
}

impl Output {
    /// Nothing to show: no words and no icon of its own (an empty line hides the item).
    pub fn is_empty(&self) -> bool {
        self.text.is_empty() && self.icon.is_empty()
    }
}

/// The longest words shown: a script that prints a page shouldn't push the bar off the screen.
const MOST: usize = 120;

/// One line of it, without control characters (a stray escape would draw as a box), cut short.
fn clean(text: &str, most: usize) -> String {
    let text: String = text.chars().map(|c| if c == '\t' { ' ' } else { c }).filter(|c| !c.is_control()).collect();
    let text = text.trim();
    if text.chars().count() > most { format!("{}…", text.chars().take(most - 1).collect::<String>().trim_end()) } else { text.to_string() }
}

fn state_of(word: &str) -> State {
    match word.trim().to_lowercase().as_str() {
        "good" | "on" | "active" | "ok" | "success" => State::Good,
        "warning" | "warn" | "critical" | "urgent" | "bad" | "error" | "alert" => State::Warn,
        _ => State::Normal,
    }
}

/// What the bar makes of a run's output: JSON when it is one object, else lines.
pub fn parse(printed: &str) -> Output {
    let trimmed = printed.trim();
    if trimmed.starts_with('{')
        && let Ok(serde_json::Value::Object(map)) = serde_json::from_str::<serde_json::Value>(trimmed)
    {
        let words = |key: &str| match map.get(key) {
            Some(serde_json::Value::String(s)) => s.clone(),
            Some(serde_json::Value::Number(n)) => n.to_string(),
            _ => String::new(),
        };
        // Waybar's class may be one word or a list of them: the first that says something counts
        let state = match map.get("class").or_else(|| map.get("state")) {
            Some(serde_json::Value::String(s)) => state_of(s),
            Some(serde_json::Value::Array(list)) => list.iter().filter_map(|v| v.as_str()).map(state_of).find(|s| *s != State::Normal).unwrap_or_default(),
            _ => State::Normal,
        };
        let gauge = map.get("percentage").and_then(|v| v.as_f64()).map(|p| (p as f32 / 100.0).clamp(0.0, 1.0));
        // A tooltip may span lines; the words are one
        let tooltip: Vec<String> = words("tooltip").lines().map(|l| clean(l, 200)).filter(|l| !l.is_empty()).take(12).collect();
        return Output { text: clean(words("text").lines().next().unwrap_or(""), MOST), tooltip: tooltip.join(" · "), icon: clean(&words("icon"), 40), state, gauge };
    }
    let mut lines = printed.lines();
    let text = clean(lines.next().unwrap_or(""), MOST);
    let tooltip = clean(lines.next().unwrap_or(""), 200);
    let state = state_of(lines.next().unwrap_or(""));
    Output { text, tooltip, icon: String::new(), state, gauge: None }
}

/// The items the bar shows (`custom/NAME` in its layout) that the config describes, in order.
pub fn placed(config: &crate::config::Config) -> Vec<(String, ScriptModule)> {
    let layout = &config.layout;
    let mut found: Vec<(String, ScriptModule)> = Vec::new();
    for item in layout.left.iter().chain(&layout.center).chain(&layout.right) {
        if let Some(name) = item.strip_prefix("custom/")
            && let Some(module) = config.modules.get(name)
            && !module.command.trim().is_empty()
            && !found.iter().any(|(n, _)| n == name)
        {
            found.push((name.to_string(), module.clone()));
        }
    }
    found
}

/// Ends a script and everything it started (a pipeline's other commands, a `sleep`): it runs in
/// a process group of its own, whose id is its own.
pub fn end_group(pid: Option<u32>) {
    if let Some(pid) = pid.and_then(|p| rustix::process::Pid::from_raw(p as i32)) {
        let _ = rustix::process::kill_process_group(pid, rustix::process::Signal::TERM);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_lines_and_waybars_json() {
        // Lines: the words, the tooltip, a state
        let plain = parse("12\n12 updates waiting\nwarning\n");
        assert_eq!((plain.text.as_str(), plain.tooltip.as_str(), plain.state), ("12", "12 updates waiting", State::Warn));
        assert!(parse("").is_empty() && parse("\n\n").is_empty());
        // JSON, as Waybar's custom modules print it
        let json = parse(r#"{"text": "  3.2 GB", "tooltip": "Disk\nfree: 3.2 GB", "class": ["low", "critical"], "percentage": 91, "icon": "cpu"}"#);
        assert_eq!(json.text, "3.2 GB");
        assert_eq!(json.tooltip, "Disk · free: 3.2 GB");
        assert_eq!((json.state, json.icon.as_str()), (State::Warn, "cpu"));
        assert!((json.gauge.unwrap() - 0.91).abs() < 1e-4);
        assert_eq!(parse(r#"{"text": 7, "class": "good"}"#), Output { text: "7".into(), state: State::Good, ..Default::default() });
        assert_eq!(parse(r#"{"percentage": 250}"#).gauge, Some(1.0));
        // Not an object: taken as words
        assert_eq!(parse("{not json").text, "{not json");
        // Escapes and tabs never reach the bar; long words are cut
        assert_eq!(parse("\u{1b}[31mred\tnow").text, "[31mred now");
        let long = parse(&"x".repeat(500));
        assert_eq!(long.text.chars().count(), MOST);
        assert!(long.text.ends_with('…'));
    }

    #[test]
    fn only_items_in_the_bar_run() {
        let text = r#"
            [layout]
            left = ["pages", "custom/updates"]
            right = ["custom/vpn", "status", "custom/missing", "custom/updates"]
            [modules.updates]
            command = "checkupdates | wc -l"
            every = 600
            left = "kitty -e sudo pacman -Syu"
            [modules.vpn]
            command = "vpn-state"
            watch = true
            [modules.unused]
            command = "true"
            [modules.empty]
        "#;
        let config: crate::config::Config = toml::from_str(text).unwrap();
        let placed = placed(&config);
        let names: Vec<&str> = placed.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(names, ["updates", "vpn"]);
        assert_eq!((placed[0].1.every, placed[0].1.left.as_str()), (600, "kitty -e sudo pacman -Syu"));
        assert!(placed[1].1.watch && placed[1].1.every == 60);
    }
}
