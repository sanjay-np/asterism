//! The desktop's right-click menu and the dock's menus, both cards at the pointer.

use super::*;

/// How wide the desktop's menu is.
pub const DESKTOP_WIDTH: f32 = 252.0;

/// The desktop's own menu, from a right click on the wallpaper or on a widget (`widget`): what
/// that widget can do, then the desktop's things. Each closes the menu once done.
pub fn desktop(ctx: &mut Ctx<'_>, widget: Option<&str>) -> Built {
    if let Some(key) = widget.and_then(|w| w.strip_prefix("dock:")) {
        return dock(ctx, key);
    }
    let w = DESKTOP_WIDTH;
    let theme = ctx.theme;
    let mut col = Col { ctx, pieces: Vec::new(), y: PAD - 6.0, w: w - PAD * 2.0 };
    let then = |action: Action| Some(Action::Both(Box::new(action), Box::new(Action::CloseMenu)));
    if let Some(kind) = widget {
        // A pet's menu says which animal it is
        let pet = kind.starts_with("pet").then(|| {
            let slot: usize = kind.strip_prefix("pet.").and_then(|n| n.parse().ok()).unwrap_or(0);
            let entries = col.ctx.config.pet.entries();
            let animal = entries.get(slot).map(|e| crate::config::pet_entry(e).0).unwrap_or_default();
            crate::pet::Species::from_name(&animal).map_or(tr("Your pet").to_string(), |s| trf("Your {}", &[&tr(s.name())]))
        });
        col.label(pet.as_deref().unwrap_or(crate::widgets::name(kind)));
        match kind {
            "note" => col.row("desk.note", Some("lyrics"), "Write the note", "", Mark::None, true, then(Action::EditNote)),
            "photos" => col.row("desk.photo", Some("skip-forward"), "Next picture", "", Mark::None, true, then(Action::NextPhoto)),
            _ if kind.starts_with("pet") => {
                let slot: usize = kind.strip_prefix("pet.").and_then(|n| n.parse().ok()).unwrap_or(0);
                let bed = col.ctx.config.pet.bed >= 0;
                col.row("desk.pet.feed", Some("coffee"), "Feed them", "", Mark::None, true, then(Action::PetFeed));
                col.row("desk.pet.play", Some("play"), "Play with a ball", "", Mark::None, true, then(Action::PetPlay));
                col.row("desk.pet.yarn", Some("play"), "Play with yarn", "", Mark::None, true, then(Action::PetYarn));
                col.row("desk.pet.bed", Some("sleep"), if bed { "Take the bed away" } else { "Give them a bed" }, "", Mark::None, true, then(Action::PetBed(!bed)));
                col.row("desk.pet.next", Some("refresh"), "Another animal", "", Mark::None, true, then(Action::PetNext(slot)));
                col.row("desk.pet.add", Some("add"), "Another pet", "", Mark::None, true, then(Action::PetAdd(String::new())));
                col.row("desk.pet.settings", Some("paw"), "Its coat, sounds, size…", "", Mark::None, true, then(Action::PetSettings(slot)));
                col.row("desk.pet.away", Some("close"), "Put it away", "", Mark::None, true, then(Action::PetAway(slot)));
            }
            _ => {}
        }
        if kind.starts_with("pet") {
        } else {
            col.row("desk.remove", Some("close"), "Take it off the desktop", "", Mark::None, true, then(Action::WidgetRemove(kind.to_string())));
        }
        col.separator();
        col.gap(4.0);
    }
    col.row("desk.arrange", Some("apps"), "Arrange widgets", "", Mark::None, true, then(Action::EditWidgets(Some(true))));
    col.row("desk.wallpaper", Some("image"), "Change wallpaper", "", Mark::None, true, then(Action::ToggleWallpapers));
    col.row("desk.random", Some("refresh"), "Another wallpaper", "", Mark::None, true, then(Action::RandomWallpaper));
    col.row("desk.settings", Some("gear-six"), "Settings", "", Mark::None, true, then(Action::ToggleSettings));
    let h = (col.y - 10.0 + PAD).round();
    let mut card = Piece::new("card", w, h);
    card.prims.push(Prim::Card { x: 0.0, y: 0.0, w, h, radius: theme.radius });
    card.pad = 14.0;
    card.blocks = true;
    let mut pieces = vec![card];
    pieces.extend(col.pieces);
    Built { w, h, pieces }
}

/// An app's menu on the dock: its windows, another one, pinned or not, close. For the trash:
/// open it, or empty it (a second click to be sure; "@trash!" is the armed one).
pub(super) fn dock(ctx: &mut Ctx<'_>, key: &str) -> Built {
    let w = DESKTOP_WIDTH;
    let theme = ctx.theme;
    let mut col = Col { ctx, pieces: Vec::new(), y: PAD - 6.0, w: w - PAD * 2.0 };
    let then = |action: Action| Some(Action::Both(Box::new(action), Box::new(Action::CloseMenu)));
    if let Some(armed) = key.strip_prefix(crate::dock::TRASH) {
        let count = col.ctx.model.trash;
        col.label("Trash");
        col.row("dock.trash.open", Some("trash"), "Open the trash", "", Mark::None, true, then(Action::DockTrash));
        let many = if count == 1 { tr("1 item").to_string() } else { trf("{} items", &[&count]) };
        if count == 0 {
            col.row("dock.trash.empty", Some("check"), "Nothing in it", "", Mark::None, false, None);
        } else if armed == "!" {
            col.row("dock.trash.empty", Some("trash-full"), "Sure? Click again", &many, Mark::None, true, then(Action::DockTrashEmpty));
        } else {
            col.row("dock.trash.empty", Some("trash-full"), "Empty the trash", &many, Mark::None, true, Some(Action::DockTrashArm));
        }
    } else {
        let items = crate::dock::items(&col.ctx.config.dock.pinned, &col.ctx.model.compositor.workspaces, &col.ctx.model.apps);
        if let Some(item) = items.into_iter().find(|i| i.key == key) {
            col.label(&item.name);
            for (n, win) in item.windows.iter().take(8).enumerate() {
                let title = if win.title.is_empty() { item.name.clone() } else { win.title.clone() };
                col.row(&format!("dock.win.{n}"), None, &title, "", Mark::Radio(win.focused), true, then(Action::Send(Command::FocusWindow(win.id))));
            }
            if !item.windows.is_empty() {
                col.separator();
                col.gap(4.0);
            }
            let open = !item.windows.is_empty();
            col.row("dock.new", Some("add"), if open { "New window" } else { "Open" }, "", Mark::None, true, then(Action::DockLaunch(item.key.clone())));
            let (icon, label) = if item.pinned { ("close", "Unpin from the dock") } else { ("check", "Keep in the dock") };
            col.row("dock.pin", Some(icon), label, "", Mark::None, true, then(Action::DockPin(item.key.clone(), !item.pinned)));
            if open {
                let label = if item.windows.len() > 1 { trf("Close all {}", &[&item.windows.len()]) } else { "Close".into() };
                col.row("dock.close", Some("close"), &label, "", Mark::None, true, then(Action::DockClose(item.key.clone())));
            }
        }
    }
    let h = (col.y - 10.0 + PAD).round();
    let mut card = Piece::new("card", w, h);
    card.prims.push(Prim::Card { x: 0.0, y: 0.0, w, h, radius: theme.radius });
    card.pad = 14.0;
    card.blocks = true;
    let mut pieces = vec![card];
    pieces.extend(col.pieces);
    Built { w, h, pieces }
}
