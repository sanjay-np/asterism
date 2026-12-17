//! Words in the user's language. The English text is the key (`tr("Sound")`), so the code reads
//! as before and anything not translated yet stays English rather than showing a key. French
//! is the one other language so far (`fr.rs`), for the bar, its menus, the control centre, the
//! day panel, the launcher, notifications, the lock screen and the dialogs; Settings is still
//! English. Values go into a translated text through `{}` (`fill`), and dates through their
//! pattern, which is translated too (French puts the day before the month).

use std::sync::atomic::{AtomicU8, Ordering};

mod fr;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lang {
    English,
    French,
}

static LANG: AtomicU8 = AtomicU8::new(0);

/// `language` from the config: "en" or "fr", else ("auto", empty, anything else) the locale's
/// (`$LC_ALL`, then `$LC_MESSAGES`, then `$LANG`, as gettext reads them).
pub fn choose(setting: &str) -> Lang {
    let setting = setting.trim().to_lowercase();
    let wanted = match setting.as_str() {
        "" | "auto" => ["LC_ALL", "LC_MESSAGES", "LANG"].iter().filter_map(|v| std::env::var(v).ok()).find(|v| !v.is_empty()).unwrap_or_default().to_lowercase(),
        _ => setting,
    };
    if wanted.starts_with("fr") { Lang::French } else { Lang::English }
}

pub fn set(lang: Lang) {
    LANG.store(lang as u8, Ordering::Relaxed);
}

pub fn lang() -> Lang {
    if LANG.load(Ordering::Relaxed) == Lang::French as u8 { Lang::French } else { Lang::English }
}

/// The text in the language, or as it is when there's no translation.
pub fn tr(english: &str) -> &str {
    match lang() {
        Lang::English => english,
        Lang::French => fr::get(english).unwrap_or(english),
    }
}

/// A translated text with values put in its `{}`s, in order.
pub fn fill(template: &str, values: &[&dyn std::fmt::Display]) -> String {
    let mut out = String::with_capacity(template.len() + 16);
    let mut values = values.iter();
    let mut rest = template;
    while let Some(at) = rest.find("{}") {
        out.push_str(&rest[..at]);
        if let Some(value) = values.next() {
            out.push_str(&value.to_string());
        }
        rest = &rest[at + 2..];
    }
    out.push_str(rest);
    out
}

/// `fill(tr(template), values)`.
pub fn trf(template: &str, values: &[&dyn std::fmt::Display]) -> String {
    fill(tr(template), values)
}

/// A date by a strftime pattern, in the language: the pattern translated (`tr`), the names of
/// days and months the language's, and a line that starts with one capitalised (French writes
/// them in small letters, but "samedi 12 décembre" heads a line).
pub fn date<Tz: chrono::TimeZone>(time: &chrono::DateTime<Tz>, pattern: &str) -> String
where
    Tz::Offset: std::fmt::Display,
{
    match lang() {
        Lang::English => written(time.format(pattern), pattern),
        Lang::French => capitalised(&written(time.format_localized(tr(pattern), chrono::Locale::fr_FR), pattern)),
    }
}

/// A formatted date as text. The pattern can be the config's own (`[clock] date`), read again
/// while it's still being typed: one chrono can't follow (a lone `%`) shows as it's written,
/// where `to_string` would panic and take the shell with it.
fn written(date: impl std::fmt::Display, pattern: &str) -> String {
    use std::fmt::Write;
    let mut out = String::new();
    if write!(out, "{date}").is_err() {
        return pattern.to_string();
    }
    out
}

/// The same for a day without a time.
pub fn day(date: chrono::NaiveDate, pattern: &str) -> String {
    match lang() {
        Lang::English => written(date.format(pattern), pattern),
        Lang::French => capitalised(&written(date.format_localized(tr(pattern), chrono::Locale::fr_FR), pattern)),
    }
}

/// Tests that switch the language, or draw words, hold this so they don't see each other's.
#[cfg(test)]
pub static SWITCHING: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// For a test: holds `SWITCHING` with the language set, English again when it's let go.
#[cfg(test)]
pub fn speaking(lang: Lang) -> impl Drop {
    struct Speaking(#[allow(dead_code)] std::sync::MutexGuard<'static, ()>);
    impl Drop for Speaking {
        fn drop(&mut self) {
            set(Lang::English);
        }
    }
    let held = SWITCHING.lock().unwrap_or_else(|e| e.into_inner());
    set(lang);
    Speaking(held)
}

fn capitalised(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map_or_else(String::new, |first| first.to_uppercase().chain(chars).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn speaks_french_when_asked() {
        assert_eq!(choose("fr"), Lang::French);
        assert_eq!(choose("EN"), Lang::English);
        let _french = speaking(Lang::French);
        assert_eq!(tr("Sound"), "Son");
        assert_eq!(tr("Not translated, so English"), "Not translated, so English");
        assert_eq!(trf("Workspace {} · {} windows", &[&2, &3]), "Espace 2 · 3 fenêtres");
        use chrono::TimeZone;
        let saturday = chrono::Local.with_ymd_and_hms(2026, 12, 12, 9, 30, 0).unwrap();
        assert_eq!(date(&saturday, "%A, %B %-d"), "Samedi 12 décembre");
        assert_eq!(day(saturday.date_naive(), "%B %Y"), "Décembre 2026");
        set(Lang::English);
        assert_eq!(tr("Sound"), "Sound");
        assert_eq!(date(&saturday, "%A, %B %-d"), "Saturday, December 12");
    }

    /// A date pattern being typed into the config mustn't take the shell down.
    #[test]
    fn a_bad_date_pattern_shows_as_written() {
        use chrono::TimeZone;
        let time = chrono::Local.with_ymd_and_hms(2026, 12, 12, 9, 30, 0).unwrap();
        for lang in [Lang::English, Lang::French] {
            let _speaking = speaking(lang);
            assert_eq!(date(&time, "%a %"), "%a %");
            assert_eq!(date(&time, "%Q"), "%Q");
            // A time of day has no place in a day alone
            assert_eq!(day(time.date_naive(), "%H:%M"), "%H:%M");
            assert_eq!(date(&time, "%d/%m"), "12/12");
        }
    }

    #[test]
    fn fills_values_in_order() {
        assert_eq!(fill("{} of {}", &[&1, &"two"]), "1 of two");
        assert_eq!(fill("{} and {}", &[&1]), "1 and ", "a missing value leaves nothing");
        assert_eq!(fill("none", &[&1]), "none");
    }

    /// Every translation keeps its `{}`s, and each text is translated once.
    #[test]
    fn translations_keep_their_places() {
        let mut seen = std::collections::HashSet::new();
        for (english, french) in fr::ALL {
            assert!(seen.insert(*english), "{english:?} twice");
            assert_eq!(english.matches("{}").count(), french.matches("{}").count(), "{english:?} → {french:?}");
            let percent = |s: &str| s.split('%').skip(1).filter_map(|p| p.chars().next()).filter(|c| c.is_ascii_alphabetic()).collect::<std::collections::BTreeSet<_>>();
            assert_eq!(percent(english), percent(french), "a date pattern keeps its fields: {english:?}");
        }
    }

    /// Every `tr("…")`, `trf("…")` and date pattern in the translated parts has its French.
    #[test]
    fn every_text_marked_is_translated() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut missing = Vec::new();
        for file in fr::FILES {
            let text = std::fs::read_to_string(root.join(file)).unwrap();
            // Not the tests at the end of a file
            let text = text.split("#[cfg(test)]").next().unwrap_or_default();
            let marked = text.match_indices("tr(\"").chain(text.match_indices("trf(\"")).map(|(at, _)| text[at..].find('"').unwrap() + at + 1);
            // Date patterns that name days or months (the order of a date is the language's)
            let patterns = text.match_indices("\"%").map(|(at, _)| at + 1);
            for (start, pattern) in marked.map(|at| (at, false)).chain(patterns.map(|at| (at, true))) {
                let Some(len) = literal_len(&text[start..]) else { continue };
                let key = unescape(&text[start..start + len]);
                if pattern && !["%A", "%a", "%B", "%b"].iter().any(|f| key.contains(f)) {
                    continue;
                }
                if fr::get(&key).is_none() {
                    missing.push(format!("{file}: {key:?}"));
                }
            }
        }
        assert!(missing.is_empty(), "not in fr.rs:\n{}", missing.join("\n"));
    }

    /// How long a Rust string literal's body is (up to its closing quote).
    fn literal_len(s: &str) -> Option<usize> {
        let mut escaped = false;
        for (i, c) in s.char_indices() {
            match c {
                '\\' if !escaped => escaped = true,
                '"' if !escaped => return Some(i),
                _ => escaped = false,
            }
        }
        None
    }

    fn unescape(s: &str) -> String {
        s.replace("\\\"", "\"").replace("\\n", "\n").replace("\\\\", "\\")
    }
}
