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
}

/// A made-up day for pictures (snapshots with `--demo`, or when the folder is empty).
pub fn sample() -> Day {
    let tasks = [("Call the bank", false), ("Water the plants", true), ("Send the slides to Ana", false), ("Book the train for Friday", false)];
    Day { tasks: tasks.iter().map(|(text, done)| Task { text: (*text).into(), done: *done }).collect(), notes: "Ideas for the weekend: the hills if it's clear, else the museum.\nBring the good camera.".into(), loaded: true }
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

/// The tasks written into the file as it is now, so the shell never drops what it doesn't
/// read: headings, prose, blank lines and indentation stay. Each task line of the file keeps
/// its place if the task is still there (its box ticked or not as the task is now), and goes
/// if it was removed; new tasks go after the last task line. Tasks are matched by their words,
/// in order, which holds because the panel only ticks, removes and adds at the end.
pub fn merge_tasks(file: &str, tasks: &[Task]) -> String {
    if file.trim().is_empty() {
        return write_tasks(tasks);
    }
    let mut used = vec![false; tasks.len()];
    let mut out: Vec<String> = Vec::new();
    let mut after_last_task = None;
    for line in file.lines() {
        let Some((lead, old, boxed)) = task_line(line) else {
            out.push(line.to_string());
            continue;
        };
        let Some(index) = (0..tasks.len()).find(|&i| !used[i] && tasks[i].text == old.text) else { continue };
        used[index] = true;
        let task = &tasks[index];
        if task.done == old.done && (boxed || !task.done) {
            out.push(line.to_string());
        } else {
            out.push(format!("{lead}{} {}", if task.done { "[x]" } else { "[ ]" }, task.text));
        }
        after_last_task = Some(out.len());
    }
    let new: Vec<String> = tasks.iter().zip(&used).filter(|(_, used)| !**used).map(|(task, _)| format!("- {} {}", if task.done { "[x]" } else { "[ ]" }, task.text.trim())).collect();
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
    match (read(&dir.join("todo.md")), read(&dir.join("notes.md"))) {
        (Ok(tasks), Ok(notes)) => Day { tasks: parse_tasks(&tasks), notes: notes.trim_end().to_string(), loaded: true },
        (Err(error), _) | (_, Err(error)) => {
            log::warn!("couldn't read the day panel's files in {}: {error}; they won't be written", dir.display());
            Day::default()
        }
    }
}

/// Both files, written to the folder (made if need be). The checklist is merged into the file
/// as it is now (`merge_tasks`), and left alone if it can't be read.
pub fn save(dir: &Path, day: &Day) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let todo = dir.join("todo.md");
    let file = read(&todo)?;
    crate::config::write_whole(&todo, merge_tasks(&file, &day.tasks).as_bytes())?;
    let mut notes = day.notes.trim_end().to_string();
    if !notes.is_empty() {
        notes.push('\n');
    }
    crate::config::write_whole(&dir.join("notes.md"), notes.as_bytes())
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
        assert_eq!(merge_tasks(file, &tasks), "# Week\n\nSome words about it.\n\n## Home\n- [ ] Water plants\n  - [ ] Buy soil\n- [x] Call the bank\n\n## Work\n- [ ] Review\n- [ ] New one\n\nThe end.\n");
        // Unchanged, the file comes back as it was; empty, it's written plainly
        assert_eq!(merge_tasks(file, &parse_tasks(file)), file);
        assert_eq!(merge_tasks("", &tasks[..1]), "# To do\n\n- [ ] Water plants\n");
    }

    #[test]
    fn leaves_files_it_cannot_read() {
        let dir = std::env::temp_dir().join(format!("asterism-day-bad-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("todo.md"), b"- [ ] caf\xe9\n").unwrap();
        assert!(!load(&dir).loaded);
        assert!(save(&dir, &Day { loaded: true, ..Day::default() }).is_err());
        assert_eq!(std::fs::read(dir.join("todo.md")).unwrap(), b"- [ ] caf\xe9\n");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn keeps_its_files() {
        let dir = std::env::temp_dir().join(format!("asterism-day-{}", std::process::id()));
        let day = Day { tasks: vec![Task { text: "Plan the week".into(), done: false }], notes: "Line one\nLine two\n\n".into(), loaded: true };
        save(&dir, &day).unwrap();
        let back = load(&dir);
        assert_eq!(back.tasks, day.tasks);
        assert_eq!(back.notes, "Line one\nLine two");
        assert_eq!(std::fs::read_to_string(dir.join("notes.md")).unwrap(), "Line one\nLine two\n");
        // Nothing there yet: empty, not an error
        assert_eq!(load(&dir.join("nowhere")), Day { loaded: true, ..Day::default() });
        let _ = std::fs::remove_dir_all(&dir);
    }
}
