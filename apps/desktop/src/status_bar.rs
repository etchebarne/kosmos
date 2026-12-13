use kosmos_design::Design;
use kosmos_design::components::STATUS_BAR_HEIGHT;
use rune::{El, row};

/// The strip along the window's bottom edge: ambient state on the left, activity on the right.
pub fn status_bar(start: Vec<El>, end: Vec<El>, design: &Design) -> El {
    let theme = &design.theme;
    let side = |key: &'static str, items: Vec<El>| items.into_iter().fold(row().key(key).h_full().min_w(0.0), El::child);
    row()
        .key("status-bar")
        .role("contentinfo")
        .h(STATUS_BAR_HEIGHT)
        .w_full()
        .justify_between()
        // Rune paints the border under the children, so they start below it to keep their hover inside the bar.
        .pt(1.0)
        .border_sides([1.0, 0.0, 0.0, 0.0], theme.border)
        .child(side("status-start", start))
        .child(side("status-end", end))
}
