//! The bar's items of your own (`crate::scripts`): a task per item, running its command every
//! so often (or keeping it running and reading each line), and telling the bar what it printed.

use super::Out;
use crate::model::{Command, Update};
use crate::scripts::{ScriptModule, end_group, parse};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, BufReader};
use tokio::sync::Notify;
use tokio::sync::mpsc::UnboundedReceiver;

/// The longest a run may take before it's ended: a script that hangs shouldn't hold its item.
const LIMIT: Duration = Duration::from_secs(30);
/// A kept-running command that ends is started again after this (longer each time it fails
/// quickly, up to a minute).
const AGAIN: Duration = Duration::from_secs(2);

struct Running {
    module: ScriptModule,
    poke: Arc<Notify>,
    task: tokio::task::JoinHandle<()>,
}

impl Drop for Running {
    fn drop(&mut self) {
        self.task.abort();
    }
}

pub async fn run(out: Out, mut commands: UnboundedReceiver<Command>) {
    let mut running: HashMap<String, Running> = HashMap::new();
    while let Some(command) = commands.recv().await {
        match command {
            Command::Scripts(wanted) => {
                // Gone or changed: ended; new or changed: started
                running.retain(|name, r| wanted.iter().any(|(n, m)| n == name && *m == r.module));
                for (name, module) in wanted {
                    if running.contains_key(&name) {
                        continue;
                    }
                    let poke = Arc::new(Notify::new());
                    let task = tokio::spawn(keep(out.clone(), name.clone(), module.clone(), poke.clone()));
                    running.insert(name, Running { module, poke, task });
                }
            }
            Command::ScriptRefresh(name) => {
                if let Some(r) = running.get(&name) {
                    r.poke.notify_one();
                }
            }
            Command::ScriptAct(name, line) => {
                crate::launcher::spawn_app(&line);
                // What it did shows at the next run: soon, once the command has had a moment
                if let Some(poke) = running.get(&name).map(|r| r.poke.clone()) {
                    tokio::spawn(async move {
                        tokio::time::sleep(Duration::from_millis(400)).await;
                        poke.notify_one();
                    });
                }
            }
            _ => {}
        }
    }
}

/// The script's process, in a group of its own so all it starts ends with it (also when the
/// task is dropped: the item was taken off the bar, or changed).
struct Group(Option<u32>);

impl Drop for Group {
    fn drop(&mut self) {
        end_group(self.0);
    }
}

fn spawn(command: &str) -> std::io::Result<tokio::process::Child> {
    super::child("sh").arg("-c").arg(command).stdout(std::process::Stdio::piped()).process_group(0).spawn()
}

async fn keep(out: Out, name: String, module: ScriptModule, poke: Arc<Notify>) {
    if module.watch {
        let mut wait = AGAIN;
        loop {
            let started = std::time::Instant::now();
            match spawn(&module.command) {
                Ok(mut child) => {
                    let _group = Group(child.id());
                    if let Some(stdout) = child.stdout.take() {
                        let mut lines = BufReader::new(stdout).lines();
                        loop {
                            tokio::select! {
                                line = lines.next_line() => match line {
                                    Ok(Some(line)) => {
                                        log::trace!("custom/{name}: {line:?}");
                                        out.send(Update::Script(name.clone(), parse(&line)));
                                    }
                                    _ => break,
                                },
                                // Asked to run again: started afresh
                                _ = poke.notified() => break,
                            }
                        }
                    }
                }
                Err(error) => log::warn!("custom/{name}: couldn't run its command: {error}"),
            }
            // One that keeps ending at once is broken: tried less often
            wait = if started.elapsed() < Duration::from_secs(10) { (wait * 2).min(Duration::from_secs(60)) } else { AGAIN };
            tokio::select! {
                _ = tokio::time::sleep(wait) => {}
                _ = poke.notified() => {}
            }
        }
    }
    loop {
        match spawn(&module.command) {
            Ok(mut child) => {
                let group = Group(child.id());
                let mut printed = Vec::new();
                let read = async {
                    if let Some(stdout) = child.stdout.take() {
                        let _ = stdout.take(64 * 1024).read_to_end(&mut printed).await;
                    }
                    let _ = child.wait().await;
                };
                if tokio::time::timeout(LIMIT, read).await.is_err() {
                    log::warn!("custom/{name}: its command took more than {} s, ended", LIMIT.as_secs());
                }
                drop(group);
                let printed = String::from_utf8_lossy(&printed);
                log::debug!("custom/{name}: {:?}", printed.lines().next().unwrap_or(""));
                out.send(Update::Script(name.clone(), parse(&printed)));
            }
            Err(error) => log::warn!("custom/{name}: couldn't run its command: {error}"),
        }
        if module.every == 0 {
            poke.notified().await;
        } else {
            tokio::select! {
                _ = tokio::time::sleep(Duration::from_secs(module.every)) => {}
                _ = poke.notified() => {}
            }
        }
    }
}
