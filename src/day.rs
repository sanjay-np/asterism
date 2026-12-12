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

#[cfg(test)]
mod tests {
    use super::*;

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
