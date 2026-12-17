//! The day panel's own things: a to-do list and notes, kept as plain files you can open anywhere
//! (`todo.md`, a Markdown checklist, and `notes.md`) in `[day] folder` (~/Documents/Asterism by
//! default). Reading and writing happen on the services thread; this is the format.

use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Task {
    pub text: String,
    pub done: bool,
}

/// What the day panel shows: the tasks and the notes, as last read or written.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Day {
    pub tasks: Vec<Task>,
    pub notes: String,
    /// Read from the folder at least once (until then, nothing is written back over it).
    pub loaded: bool,
    /// What's wrong with the files, for the panel to say.
    pub trouble: Option<Trouble>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Trouble {
    /// They can't be read, so nothing can be written over them: the panel takes nothing.
    Unreadable(String),
    /// The last changes couldn't be written; they're kept and tried again.
    Unsaved(String),
}

impl Day {
    /// Whether the panel takes changes: not while its files can't be read.
    pub fn locked(&self) -> bool {
        matches!(self.trouble, Some(Trouble::Unreadable(_)))
    }
}

/// A made-up day for pictures (snapshots with `--demo`, or when the folder is empty).
pub fn sample() -> Day {
    let tasks = [("Call the bank", false), ("Water the plants", true), ("Send the slides to Ana", false), ("Book the train for Friday", false)];
    Day { tasks: tasks.iter().map(|(text, done)| Task { text: (*text).into(), done: *done }).collect(), notes: "Ideas for the weekend: the hills if it's clear, else the museum.\nBring the good camera.".into(), loaded: true, trouble: None }
}

/// The folder the files live in.
pub fn folder(configured: &str) -> PathBuf {
    let configured = configured.trim();
    if configured.is_empty() { crate::config::home().join("Documents").join("Asterism") } else { crate::config::expand_home(configured) }
}

/// The tasks in a Markdown checklist: `- [ ] to do`, `- [x] done` (`*` too, any case of x); a
/// plain `- item` is a task not done. Headings, blank lines and anything else are passed over.
pub fn parse_tasks(text: &str) -> Vec<Task> {
    text.lines().filter_map(|line| task_line(line).map(|(_, task, _)| task)).collect()
}

/// One line read as a task: what comes before its box (indent and bullet), the task, and whether
/// it had a box at all (a plain `- item` has none).
fn task_line(line: &str) -> Option<(&str, Task, bool)> {
    let trimmed = line.trim_start();
    let indent = &line[..line.len() - trimmed.len()];
    let trimmed = trimmed.trim_end();
    let rest = trimmed.strip_prefix("- ").or_else(|| trimmed.strip_prefix("* "))?.trim_start();
    let lead = &line[..indent.len() + 2];
    let (done, text, boxed) = if let Some(rest) = rest.strip_prefix("[ ]") {
        (false, rest, true)
    } else if let Some(rest) = rest.strip_prefix("[x]").or_else(|| rest.strip_prefix("[X]")) {
        (true, rest, true)
    } else {
        (false, rest, false)
    };
    let text = text.trim();
    (!text.is_empty()).then(|| (lead, Task { text: text.to_string(), done }, boxed))
}

/// What becomes of the tasks when the panel's list and the file both moved on from `base`, the
/// list as last read or written: for each of the file's, whether it stays and ticked or not
/// (`None`: removed here); then the panel's new ones, by index, to go after them. So a task
/// added to the file elsewhere (an editor, a sync from the phone) is never taken for one removed
/// here, nor one removed there brought back. Tasks are matched by their words, in order, which
/// holds because the panel only ticks, removes and adds at the end.
fn reconcile(base: &[Task], ours: &[Task], file: &[Task]) -> (Vec<Option<bool>>, Vec<usize>) {
    // The first task of `list` with these words not taken yet
    let take = |list: &[Task], taken: &mut [bool], text: &str| {
        let at = (0..list.len()).find(|&i| !taken[i] && list[i].text == text)?;
        taken[at] = true;
        Some(at)
    };
    let mut in_base = vec![false; base.len()];
    // Which of ours each of the base's is; the rest of ours were added here
    let mut ours_of = vec![None; base.len()];
    let mut new = Vec::new();
    for (i, task) in ours.iter().enumerate() {
        match take(base, &mut in_base, &task.text) {
            Some(at) => ours_of[at] = Some(i),
            None => new.push(i),
        }
    }
    let mut in_file = vec![false; base.len()];
    let stay = file
        .iter()
        .map(|task| match take(base, &mut in_file, &task.text) {
            // Ticked here, or as the file says
            Some(at) => ours_of[at].map(|i| if ours[i].done != base[at].done { ours[i].done } else { task.done }),
            // New in the file: added there, or both here and there
            None => Some(match new.iter().position(|&i| ours[i].text == task.text) {
                Some(at) => ours[new.remove(at)].done,
                None => task.done,
            }),
        })
        .collect();
    (stay, new)
}

/// The notes when both moved on from `base`: ours, with the lines added elsewhere after them.
/// Nothing written on either side is lost, and ours stay where they were, so the cursor does too.
fn reconcile_notes(base: &str, ours: &str, file: &str) -> String {
    let same = |a: &str, b: &str| a.trim_end() == b.trim_end();
    if same(file, base) || same(file, ours) {
        return ours.to_string();
    }
    if same(ours, base) {
        return file.to_string();
    }
    let mut known: Vec<&str> = base.lines().chain(ours.lines()).collect();
    let added: Vec<&str> = file
        .lines()
        .filter(|line| !line.trim().is_empty())
        .filter(|line| match known.iter().position(|k| k == line) {
            Some(at) => {
                known.swap_remove(at);
                false
            }
            None => true,
        })
        .collect();
    if added.is_empty() {
        return ours.to_string();
    }
    let gap = if ours.is_empty() || ours.ends_with('\n') { "" } else { "\n" };
    format!("{ours}{gap}{}", added.join("\n"))
}

/// The panel's day with what the files say now, both having started from `base`.
pub fn merge(base: &Day, ours: &Day, file: &Day) -> Day {
    let tasks = if file.tasks.is_empty() && ours.tasks != base.tasks {
        // Emptied (or cut short by another program's writing) while there were changes here: kept
        ours.tasks.clone()
    } else {
        let (stay, new) = reconcile(&base.tasks, &ours.tasks, &file.tasks);
        let kept = file.tasks.iter().zip(stay).filter_map(|(task, done)| Some(Task { text: task.text.clone(), done: done? }));
        kept.chain(new.into_iter().map(|i| ours.tasks[i].clone())).collect()
    };
    Day { tasks, notes: reconcile_notes(&base.notes, &ours.notes, &file.notes), loaded: true, trouble: None }
}

/// The tasks written into the file as it is now, so the shell never drops what it doesn't
/// read: headings, prose, blank lines and indentation stay. Each task line of the file keeps
/// its place if the task is still there (its box ticked or not as the task is now), and goes
/// if it was removed since `base`; new tasks go after the last task line (`reconcile`).
pub fn merge_tasks(file: &str, base: &[Task], tasks: &[Task]) -> String {
    if file.trim().is_empty() {
        return write_tasks(tasks);
    }
    let there = parse_tasks(file);
    // (a file left without tasks gets all of ours, as in `merge`)
    let (stay, new) = reconcile(if there.is_empty() { &[] } else { base }, tasks, &there);
    let mut stay = stay.into_iter();
    let mut out: Vec<String> = Vec::new();
    let mut after_last_task = None;
    for line in file.lines() {
        let Some((lead, old, boxed)) = task_line(line) else {
            out.push(line.to_string());
            continue;
        };
        let Some(done) = stay.next().flatten() else { continue };
        if done == old.done && (boxed || !done) {
            out.push(line.to_string());
        } else {
            out.push(format!("{lead}{} {}", if done { "[x]" } else { "[ ]" }, old.text));
        }
        after_last_task = Some(out.len());
    }
    let new: Vec<String> = new.into_iter().map(|i| format!("- {} {}", if tasks[i].done { "[x]" } else { "[ ]" }, tasks[i].text.trim())).collect();
    let at = after_last_task.unwrap_or(out.len());
    out.splice(at..at, new);
    let mut text = out.join("\n");
    text.push('\n');
    text
}

/// The tasks as the checklist file says them.
pub fn write_tasks(tasks: &[Task]) -> String {
    let mut out = String::from("# To do\n\n");
    for task in tasks {
        out.push_str(if task.done { "- [x] " } else { "- [ ] " });
        out.push_str(task.text.trim());
        out.push('\n');
    }
    out
}

/// A file's text; a missing one is empty, any other failure (not text, no permission, a folder
/// not mounted yet) an error.
fn read(path: &Path) -> std::io::Result<String> {
    match std::fs::read_to_string(path) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
        other => other,
    }
}

/// Both files, read from the folder (missing ones are empty). If either can't be read, the day
/// isn't `loaded`, so nothing is ever written back over files the shell couldn't see.
pub fn load(dir: &Path) -> Day {
    match read_both(dir) {
        Ok((tasks, notes)) => Day { tasks: parse_tasks(&tasks), notes: notes.trim_end().to_string(), loaded: true, trouble: None },
        Err(error) => {
            log::warn!("couldn't read the day panel's files in {}: {error}; they won't be written", dir.display());
            Day { trouble: Some(Trouble::Unreadable(error.to_string())), ..Day::default() }
        }
    }
}

fn read_both(dir: &Path) -> std::io::Result<(String, String)> {
    let named = |name: &str| read(&dir.join(name)).map_err(|error| std::io::Error::new(error.kind(), format!("{name}: {error}")));
    Ok((named("todo.md")?, named("notes.md")?))
}

/// Both files, written to the folder (made if need be): the changes made since `base` (the day
/// as last read or written) put into the files as they are now, so what was written there
/// meanwhile stays. A file with nothing to change isn't touched, and neither is if one can't be
/// read. Says what the files hold now.
pub fn save(dir: &Path, base: &Day, day: &Day) -> std::io::Result<Day> {
    std::fs::create_dir_all(dir)?;
    let (todo, notes) = read_both(dir)?;
    let file = Day { tasks: parse_tasks(&todo), notes: notes.trim_end().to_string(), loaded: true, trouble: None };
    if day.tasks != base.tasks {
        let text = merge_tasks(&todo, &base.tasks, &day.tasks);
        if text != todo {
            crate::config::write_whole(&dir.join("todo.md"), text.as_bytes())?;
        }
    }
    let mut merged = merge(base, day, &file);
    merged.notes.truncate(merged.notes.trim_end().len());
    if merged.notes != file.notes {
        let mut text = merged.notes.clone();
        if !text.is_empty() {
            text.push('\n');
        }
        crate::config::write_whole(&dir.join("notes.md"), text.as_bytes())?;
    }
    Ok(merged)
}

/// Typing in the notes at a cursor: a byte offset into the text, kept on a character's edge.
/// Lines here are the text's own (between newlines), not as wrapped on screen.
pub mod edit {
    /// The cursor put back inside the text and on a character's edge (the text may have been
    /// read again from its file since).
    pub fn fix(text: &str, at: usize) -> usize {
        let mut at = at.min(text.len());
        while !text.is_char_boundary(at) {
            at -= 1;
        }
        at
    }

    pub fn insert(text: &mut String, at: &mut usize, typed: &str) {
        *at = fix(text, *at);
        text.insert_str(*at, typed);
        *at += typed.len();
    }

    /// The character before the cursor; false when there's none.
    pub fn backspace(text: &mut String, at: &mut usize) -> bool {
        let from = left(text, *at);
        let changed = from < fix(text, *at);
        text.replace_range(from..fix(text, *at), "");
        *at = from;
        changed
    }

    /// The character after the cursor; false when there's none.
    pub fn delete(text: &mut String, at: usize) -> bool {
        let (at, to) = (fix(text, at), right(text, at));
        text.replace_range(at..to, "");
        to > at
    }

    /// The word before the cursor and the spaces after it (stopping at a line's start).
    pub fn delete_word(text: &mut String, at: &mut usize) -> bool {
        let from = word_left(text, *at);
        let changed = from < fix(text, *at);
        text.replace_range(from..fix(text, *at), "");
        *at = from;
        changed
    }

    pub fn left(text: &str, at: usize) -> usize {
        let at = fix(text, at);
        text[..at].char_indices().next_back().map_or(0, |(i, _)| i)
    }

    pub fn right(text: &str, at: usize) -> usize {
        let at = fix(text, at);
        text[at..].chars().next().map_or(at, |c| at + c.len_utf8())
    }

    /// The start of the word before (over spaces first), not past a line's start unless
    /// already there.
    pub fn word_left(text: &str, at: usize) -> usize {
        let at = fix(text, at);
        let before = &text[..at];
        if before.ends_with('\n') {
            return at - 1;
        }
        let line = before.rfind('\n').map_or(0, |i| i + 1);
        let trimmed = before[line..].trim_end_matches([' ', '\t']).len() + line;
        before[line..trimmed].rfind([' ', '\t']).map_or(line, |i| line + i + 1)
    }

    /// The end of the word after (over spaces first), not past a line's end unless already
    /// there.
    pub fn word_right(text: &str, at: usize) -> usize {
        let at = fix(text, at);
        let after = &text[at..];
        if after.starts_with('\n') {
            return at + 1;
        }
        let line = after.find('\n').unwrap_or(after.len());
        let skipped = after[..line].len() - after[..line].trim_start_matches([' ', '\t']).len();
        after[skipped..line].find([' ', '\t']).map_or(at + line, |i| at + skipped + i)
    }

    pub fn home(text: &str, at: usize) -> usize {
        let at = fix(text, at);
        text[..at].rfind('\n').map_or(0, |i| i + 1)
    }

    pub fn end(text: &str, at: usize) -> usize {
        let at = fix(text, at);
        text[at..].find('\n').map_or(text.len(), |i| at + i)
    }

    /// The same column (in characters) on the line above, or its end when it's shorter; the
    /// text's start from the first line.
    pub fn up(text: &str, at: usize) -> usize {
        let start = home(text, at);
        if start == 0 {
            return 0;
        }
        let column = text[start..fix(text, at)].chars().count();
        let above = home(text, start - 1);
        column_on(text, above, column)
    }

    /// The same column on the line below, or its end; the text's end from the last line.
    pub fn down(text: &str, at: usize) -> usize {
        let start = home(text, at);
        let stop = end(text, at);
        if stop == text.len() {
            return text.len();
        }
        let column = text[start..fix(text, at)].chars().count();
        column_on(text, stop + 1, column)
    }

    fn column_on(text: &str, start: usize, column: usize) -> usize {
        let stop = end(text, start);
        text[start..stop].char_indices().nth(column).map_or(stop, |(i, _)| start + i)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notes_are_edited_at_the_cursor() {
        use edit::*;
        let mut text = String::from("Buy milk\nCall Ana");
        let mut at = 3;
        insert(&mut text, &mut at, "é");
        assert_eq!((text.as_str(), at), ("Buyé milk\nCall Ana", 5));
        assert_eq!(left(&text, at), 3, "back over a two-byte character");
        assert_eq!(fix(&text, 4), 3, "never inside a character");
        assert!(backspace(&mut text, &mut at));
        assert_eq!((text.as_str(), at), ("Buy milk\nCall Ana", 3));
        assert!(delete(&mut text, at));
        assert_eq!(text, "Buymilk\nCall Ana");
        text = "Buy milk\nCall Ana".into();

        // Words stop at a line's edges
        assert_eq!(word_left(&text, 8), 4);
        assert_eq!(word_left(&text, 4), 0);
        assert_eq!(word_left(&text, 9), 8, "from a line's start, back over its newline");
        assert_eq!(word_right(&text, 0), 3);
        assert_eq!(word_right(&text, 3), 8);
        assert_eq!(word_right(&text, 8), 9);
        let mut at = 8;
        assert!(delete_word(&mut text, &mut at));
        assert_eq!((text.as_str(), at), ("Buy \nCall Ana", 4));
        text = "Buy milk\nCall Ana".into();

        // Lines keep their column, or end where the line does
        assert_eq!((home(&text, 12), end(&text, 12)), (9, 17));
        assert_eq!(down(&text, 2), 11);
        assert_eq!(up(&text, 16), 7);
        assert_eq!(up(&text, 3), 0, "the first line's up is the start");
        assert_eq!(down(&text, 12), text.len(), "the last line's down is the end");
        assert_eq!(down("long line\nab", 7), 12, "a short line below: its end");
        assert!(!backspace(&mut text, &mut 0));
        assert!(!delete(&mut text, 99), "past the end is the end");
    }

    #[test]
    fn reads_a_checklist() {
        let tasks = parse_tasks("# To do\n\n- [ ] Call the bank\n- [x] Buy milk\n* [X] Water plants\n- plain item\nsome prose\n-   [ ]   spaced  \n- [ ]\n");
        let texts: Vec<(&str, bool)> = tasks.iter().map(|t| (t.text.as_str(), t.done)).collect();
        assert_eq!(texts, [("Call the bank", false), ("Buy milk", true), ("Water plants", true), ("plain item", false), ("spaced", false)]);
    }

    #[test]
    fn writes_what_it_reads() {
        let tasks = vec![Task { text: "One".into(), done: false }, Task { text: "Two".into(), done: true }];
        assert_eq!(parse_tasks(&write_tasks(&tasks)), tasks);
        assert_eq!(write_tasks(&tasks), "# To do\n\n- [ ] One\n- [x] Two\n");
    }

    #[test]
    fn keeps_what_it_does_not_read() {
        let file = "# Week\n\nSome words about it.\n\n## Home\n- [ ] Water plants\n  - [ ] Buy soil\n- Call the bank\n\n## Work\n* [X] Slides\n- [ ] Review\n\nThe end.\n";
        let mut tasks = parse_tasks(file);
        tasks[2].done = true; // Call the bank
        tasks.retain(|t| t.text != "Slides");
        tasks.push(Task { text: "New one".into(), done: false });
        assert_eq!(merge_tasks(file, &parse_tasks(file), &tasks), "# Week\n\nSome words about it.\n\n## Home\n- [ ] Water plants\n  - [ ] Buy soil\n- [x] Call the bank\n\n## Work\n- [ ] Review\n- [ ] New one\n\nThe end.\n");
        // Unchanged, the file comes back as it was; empty, it's written plainly
        assert_eq!(merge_tasks(file, &parse_tasks(file), &parse_tasks(file)), file);
        assert_eq!(merge_tasks("", &[], &tasks[..1]), "# To do\n\n- [ ] Water plants\n");
    }

    fn tasks(list: &[(&str, bool)]) -> Vec<Task> {
        list.iter().map(|(text, done)| Task { text: (*text).into(), done: *done }).collect()
    }

    fn a_day(list: &[(&str, bool)], notes: &str) -> Day {
        Day { tasks: tasks(list), notes: notes.into(), loaded: true, trouble: None }
    }

    /// The folder is synced from a phone while the panel is open.
    #[test]
    fn changes_made_elsewhere_stay() {
        let base = a_day(&[("Call", false), ("Milk", false), ("Post", false)], "One");
        // Here: Call ticked, Post removed, Slides added. There: Bread added, Milk ticked
        let ours = a_day(&[("Call", true), ("Milk", false), ("Slides", false)], "One\nhere\n");
        let file = a_day(&[("Call", false), ("Bread", false), ("Milk", true), ("Post", false)], "One\nthere");
        let merged = merge(&base, &ours, &file);
        assert_eq!(merged.tasks, tasks(&[("Call", true), ("Bread", false), ("Milk", true), ("Slides", false)]));
        assert_eq!(merged.notes, "One\nhere\nthere");
        let text = merge_tasks(&write_tasks(&file.tasks), &base.tasks, &ours.tasks);
        assert_eq!(parse_tasks(&text), merged.tasks, "the file and the panel agree");
        // Removed there, untouched here: gone, not brought back
        assert_eq!(merge(&base, &ours, &a_day(&[("Call", false)], "One")).tasks, tasks(&[("Call", true), ("Slides", false)]));
        // The same words twice are two tasks
        let twice = a_day(&[("A", true), ("A", false)], "");
        assert_eq!(merge(&twice, &a_day(&[("A", false)], ""), &twice).tasks, tasks(&[("A", false)]));
        // An empty file (perhaps half written by a sync) doesn't take the list with it
        assert_eq!(merge(&base, &ours, &a_day(&[], "")).tasks, ours.tasks);
        assert_eq!(parse_tasks(&merge_tasks("# To do\n", &base.tasks, &ours.tasks)), ours.tasks);
    }

    /// The answers to a read and to a write come back after more was typed.
    #[test]
    fn nothing_typed_meanwhile_is_lost() {
        // Typed before the files were first read
        let typed = Day { tasks: tasks(&[("New", false)]), notes: "typed ".into(), ..Day::default() };
        let file = a_day(&[("Old", false)], "kept");
        let day = merge(&Day::default(), &typed, &file);
        assert_eq!((day.tasks, day.notes.as_str(), day.loaded), (tasks(&[("Old", false), ("New", false)]), "typed \nkept", true));
        // Typed on while a write was under way: what was sent is the base, and the space just
        // typed isn't trimmed from under the cursor
        let sent = a_day(&[("Old", false)], "a line");
        let now = a_day(&[("Old", true)], "a line ");
        let merged = merge(&sent, &now, &sent);
        assert_eq!((merged.tasks, merged.notes.as_str()), (now.tasks, "a line "));
        // Nothing changed here: simply what the files say
        assert_eq!(merge(&file, &file, &sent), sent);
    }

    #[test]
    fn a_save_leaves_what_it_did_not_change() {
        let dir = std::env::temp_dir().join(format!("asterism-day-merge-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("todo.md"), "- [ ] Call\n").unwrap();
        std::fs::write(dir.join("notes.md"), "Mine\n\n\n").unwrap();
        let base = load(&dir);
        std::fs::write(dir.join("todo.md"), "# Shopping\n- [ ] Buy bread\n- [ ] Call\n").unwrap();
        let mut ours = base.clone();
        ours.tasks[0].done = true;
        let written = save(&dir, &base, &ours).unwrap();
        assert_eq!(std::fs::read_to_string(dir.join("todo.md")).unwrap(), "# Shopping\n- [ ] Buy bread\n- [x] Call\n");
        assert_eq!(std::fs::read_to_string(dir.join("notes.md")).unwrap(), "Mine\n\n\n", "not rewritten");
        assert_eq!(written.tasks, tasks(&[("Buy bread", false), ("Call", true)]));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn leaves_files_it_cannot_read() {
        let dir = std::env::temp_dir().join(format!("asterism-day-bad-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("todo.md"), b"- [ ] caf\xe9\n").unwrap();
        let day = load(&dir);
        assert!(!day.loaded && day.locked(), "{day:?}");
        assert!(save(&dir, &Day::default(), &Day { tasks: vec![Task { text: "New".into(), done: false }], loaded: true, ..Day::default() }).is_err());
        assert_eq!(std::fs::read(dir.join("todo.md")).unwrap(), b"- [ ] caf\xe9\n");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn keeps_its_files() {
        let dir = std::env::temp_dir().join(format!("asterism-day-{}", std::process::id()));
        let day = Day { tasks: vec![Task { text: "Plan the week".into(), done: false }], notes: "Line one\nLine two\n\n".into(), loaded: true, trouble: None };
        let written = save(&dir, &Day::default(), &day).unwrap();
        assert_eq!(written, load(&dir), "says what the files hold");
        let back = load(&dir);
        assert_eq!(back.tasks, day.tasks);
        assert_eq!(back.notes, "Line one\nLine two");
        assert_eq!(std::fs::read_to_string(dir.join("notes.md")).unwrap(), "Line one\nLine two\n");
        // Nothing there yet: empty, not an error
        assert_eq!(load(&dir.join("nowhere")), Day { loaded: true, ..Day::default() });
        let _ = std::fs::remove_dir_all(&dir);
    }
}
