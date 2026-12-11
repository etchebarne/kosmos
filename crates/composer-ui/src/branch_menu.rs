//! The folder's branch, and a way to switch it while no turn is running. Absent outside a repository.

use std::collections::HashMap;

use kosmos_app::{Kosmos, call_error_message};
use kosmos_contracts::{Branches, BranchesListMethod, BranchesListParams, BranchesSwitchMethod, BranchesSwitchParams};
use kosmos_design::components::{menu, radio_item};
use kosmos_design::spacing::space;
use kosmos_design::typography::medium;
use kosmos_design::{Design, icons};
use rune::{El, LiveRegion, Tx, icon, row, text};
use rune_kit::Placement;

use crate::footer_trigger::FooterTrigger;

#[derive(Default)]
struct FolderBranches {
    /// None until the server has answered for this folder.
    branches: Option<Branches>,
    error: Option<String>,
    open: bool,
}

#[derive(Default)]
struct BranchMenus {
    by_cwd: HashMap<String, FolderBranches>,
}

fn folder<'a>(state: &'a Kosmos, cwd: &str) -> Option<&'a FolderBranches> {
    state.features.get::<BranchMenus>()?.by_cwd.get(cwd)
}

fn folder_mut<'a>(state: &'a mut Kosmos, cwd: &str) -> &'a mut FolderBranches {
    state.features.get_mut::<BranchMenus>().by_cwd.entry(cwd.to_owned()).or_default()
}

fn read(state: &mut Kosmos, cwd: &str) {
    let asked = cwd.to_owned();
    state.server.call::<BranchesListMethod>(BranchesListParams { cwd: cwd.to_owned() }, move |state, _, answer| {
        if let Ok(branches) = answer {
            folder_mut(state, &asked).branches = Some(branches);
        }
    });
}

/// Branches change behind the app's back, in a terminal or by the agent itself, so every folder
/// shown is read again when the window comes back.
pub(crate) fn read_all(state: &mut Kosmos) {
    let folders: Vec<String> = state.features.get::<BranchMenus>().map(|menus| menus.by_cwd.keys().cloned().collect()).unwrap_or_default();
    folders.iter().for_each(|cwd| read(state, cwd));
}

/// Reads the folder again each time the menu is shown or a turn starts or ends. What was known of
/// it stays up meanwhile; an old refusal doesn't.
fn shown(state: &mut Kosmos, cwd: &str) {
    folder_mut(state, cwd).error = None;
    read(state, cwd);
}

/// What the server would have said and done, set by hand: for galleries and tests, which have no server.
pub(crate) fn stage(state: &mut Kosmos, cwd: &str, branches: Branches, open: bool, error: Option<String>) {
    *folder_mut(state, cwd) = FolderBranches { branches: Some(branches), error, open };
}

fn switch_to(state: &mut Kosmos, cwd: &str, branch: &str) {
    let folder = folder_mut(state, cwd);
    (folder.open, folder.error) = (false, None);
    let asked = cwd.to_owned();
    state.server.call::<BranchesSwitchMethod>(BranchesSwitchParams { cwd: cwd.to_owned(), branch: branch.to_owned() }, move |state, _, answer| {
        let folder = folder_mut(state, &asked);
        match answer {
            Ok(branches) => folder.branches = Some(branches),
            Err(failure) => folder.error = Some(call_error_message(&failure)),
        }
    });
}

pub(crate) fn branch_menu(state: &Kosmos, design: &Design, layer: &mut Vec<El>, cwd: &str, disabled: bool, compact: bool) -> El {
    let mounted = cwd.to_owned();
    // Keyed by both, so a change of either mounts it again and reads the branches anew.
    let holder = row().key(format!("branch-menu:{disabled}:{cwd}")).shrink().center_y().gap(space(0.5)).on_mount(move |state: &mut Kosmos, _: &mut Tx| shown(state, &mounted));
    let Some(folder) = folder(state, cwd) else { return holder };
    let known = folder.branches.as_ref().filter(|branches| branches.current.is_some() || !branches.branches.is_empty());
    holder.children(known.map(|branches| switcher(design, layer, cwd, (disabled, compact), folder.open, branches))).children(folder.error.as_deref().map(|error| failure(design, error)))
}

fn switcher(design: &Design, layer: &mut Vec<El>, cwd: &str, (disabled, compact): (bool, bool), open: bool, branches: &Branches) -> El {
    let theme = &design.theme;
    let current = branches.current.as_deref();
    let label = text(current.unwrap_or("Detached")).font(medium(theme.text.label)).color(theme.muted_foreground).truncate();
    let content = vec![icon(&icons::GIT_BRANCH, space(3.5)).color(theme.muted_foreground), label];
    let key = format!("branches:{}", cwd.replace('/', "_"));
    let toggled = cwd.to_owned();
    let trigger = FooterTrigger { key: format!("{key}-button"), name: "Branch", content, open, disabled, compact }
        .build(design, move |state: &mut Kosmos, _: &mut Tx| folder_mut(state, &toggled).open ^= true);
    let closed = cwd.to_owned();
    let listed = branches.branches.iter().fold(menu(key).label("Branch").placement(Placement::TopStart).min_width(space(48.0)).max_width(space(80.0)), |menu, branch| {
        let (folder, picked) = (cwd.to_owned(), branch.clone());
        menu.item(radio_item(branch, Some(branch.as_str()) == current).on_select(move |state: &mut Kosmos| switch_to(state, &folder, &picked)))
    });
    listed.trigger(trigger).open(open && !disabled).on_close(move |state: &mut Kosmos| folder_mut(state, &closed).open = false).build(&design.kit, layer).shrink()
}

/// Why git refused, said beside the branch.
fn failure(design: &Design, error: &str) -> El {
    text(error).role("alert").live_region(LiveRegion::Assertive).font(design.theme.text.xs).color(design.theme.destructive_foreground).truncate()
}
