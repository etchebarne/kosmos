use kosmos_contracts::Workspace;
use kosmos_design::Design;
use kosmos_design::spacing::space;
use kosmos_design::typography::{SEMIBOLD, weighted};
use rune::{El, el, text};

use crate::workspace_identity::{identity_hue, monogram};

/// A workspace's square mark in the title bar: two letters for its folder on a hue of its own.
/// Custom icons, when they arrive, take its place here.
pub fn workspace_icon(workspace: &Workspace, design: &Design) -> El {
    let theme = &design.theme;
    let identity = theme.identity_for(identity_hue(&workspace.path));
    let letters = text(monogram(&workspace.name)).font(weighted(theme.text.caption, SEMIBOLD)).color(identity.ink);
    identity.washed(el().size(space(6.0), space(6.0)).radius(theme.radius.md).center().a11y_hidden().child(letters))
}
