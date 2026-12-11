//! `packages/contracts/tests/layout.test.ts`, "layout edits", case for case.

use kosmos_contracts::*;

fn thread(id: &str) -> Tab {
    thread_of(id, &format!("t-{id}"))
}

fn thread_of(id: &str, thread_id: &str) -> Tab {
    Tab::Thread { id: id.to_owned(), thread_id: thread_id.to_owned() }
}

fn draft(id: &str) -> Tab {
    Tab::NewThread { id: id.to_owned() }
}

fn apply(layout: Layout, edits: &[LayoutEdit]) -> Layout {
    edits.iter().fold(layout, |layout, edit| apply_layout_edit(&layout, edit))
}

fn open(tab: Tab, pane_id: Option<&str>) -> LayoutEdit {
    LayoutEdit::Open { tab, pane_id: pane_id.map(str::to_owned) }
}

fn activate(tab_id: &str) -> LayoutEdit {
    LayoutEdit::Activate { tab_id: tab_id.to_owned() }
}

fn close(tab_id: &str) -> LayoutEdit {
    LayoutEdit::Close { tab_id: tab_id.to_owned() }
}

fn move_to(tab_id: &str, pane_id: &str, index: u64) -> LayoutEdit {
    LayoutEdit::Move { tab_id: tab_id.to_owned(), pane_id: pane_id.to_owned(), index }
}

fn split(tab: Tab, pane_id: &str, edge: PaneEdge, new_pane_id: &str, split_id: &str) -> LayoutEdit {
    LayoutEdit::Split { tab, pane_id: pane_id.to_owned(), edge, new_pane_id: new_pane_id.to_owned(), split_id: split_id.to_owned() }
}

fn resize(split_id: &str, ratio: f64) -> LayoutEdit {
    LayoutEdit::Resize { split_id: split_id.to_owned(), ratio }
}

fn retarget(tab_id: &str, thread_id: &str) -> LayoutEdit {
    LayoutEdit::Retarget { tab_id: tab_id.to_owned(), thread_id: thread_id.to_owned() }
}

/// Two panes side by side: `left` holding a and b, `right` holding c.
fn two_panes() -> Layout {
    apply(single_pane_layout("left", thread("a")), &[open(thread("b"), None), split(thread("c"), "left", PaneEdge::Right, "right", "s")])
}

fn tab_ids(layout: &Layout) -> Vec<Vec<&str>> {
    layout_panes(&layout.root).into_iter().map(|pane| pane.tabs.iter().map(Tab::id).collect()).collect()
}

fn as_pane(node: &PaneNode) -> &Pane {
    match node {
        PaneNode::Pane(pane) => pane,
        PaneNode::Split(split) => panic!("{} is a split", split.id),
    }
}

fn as_split(node: &PaneNode) -> &Split {
    match node {
        PaneNode::Split(split) => split,
        PaneNode::Pane(pane) => panic!("{} is a pane", pane.id),
    }
}

fn active_tab_of<'a>(layout: &'a Layout, tab_id: &str) -> Option<&'a str> {
    pane_of_tab(layout, tab_id).and_then(|pane| pane.active_tab_id.as_deref())
}

#[test]
fn a_tab_opens_after_the_active_one_and_takes_focus() {
    let layout = apply(single_pane_layout("p", thread("a")), &[open(thread("b"), None), activate("a"), open(draft("c"), None)]);
    assert_eq!(tab_ids(&layout), [["a", "c", "b"]]);
    assert_eq!(active_tab_of(&layout, "c"), Some("c"));
}

#[test]
fn a_thread_already_open_anywhere_is_shown_where_it_is_not_opened_twice() {
    let layout = apply(two_panes(), &[open(thread_of("other", "t-a"), Some("right"))]);
    assert_eq!(tab_ids(&layout), [vec!["a", "b"], vec!["c"]]);
    assert_eq!(layout.active_pane_id, "left");
    assert_eq!(active_tab_of(&layout, "a"), Some("a"));
}

#[test]
fn closing_the_active_tab_activates_the_one_after_it_else_the_one_before() {
    let base = apply(single_pane_layout("p", thread("a")), &[open(thread("b"), None), open(thread("c"), None), activate("b")]);
    assert_eq!(as_pane(&apply(base.clone(), &[close("b")]).root).active_tab_id.as_deref(), Some("c"));
    assert_eq!(as_pane(&apply(base, &[activate("c"), close("c")]).root).active_tab_id.as_deref(), Some("b"));
}

#[test]
fn the_last_pane_stays_when_emptied_any_other_goes_its_sibling_taking_focus() {
    let emptied = apply(single_pane_layout("p", thread("a")), &[close("a")]);
    assert_eq!(emptied.root, PaneNode::Pane(Pane { id: "p".to_owned(), tabs: vec![], active_tab_id: None }));
    let closed = apply(two_panes(), &[close("c")]);
    assert_eq!(as_pane(&closed.root).id, "left");
    assert_eq!(closed.active_pane_id, "left");
}

#[test]
fn a_split_puts_the_tab_in_a_new_pane_on_that_edge_moving_it_out_of_its_own() {
    let layout = apply(two_panes(), &[split(thread("b"), "right", PaneEdge::Top, "top", "s2")]);
    assert_eq!(tab_ids(&layout), [["a"], ["b"], ["c"]]);
    let root = as_split(&layout.root);
    let inner = as_split(&root.second);
    assert_eq!((root.axis, inner.axis), (SplitAxis::Row, SplitAxis::Column));
    assert_eq!((inner.first.id(), inner.second.id()), ("top", "right"));
    assert_eq!(layout.active_pane_id, "top");
}

#[test]
fn a_pane_cant_be_split_off_its_only_tab() {
    let layout = two_panes();
    assert_eq!(apply(layout.clone(), &[split(thread("c"), "right", PaneEdge::Left, "n", "s2")]), layout);
}

#[test]
fn splitting_away_a_panes_only_tab_into_another_pane_removes_the_emptied_one() {
    let layout = apply(two_panes(), &[split(thread("c"), "left", PaneEdge::Bottom, "n", "s2")]);
    assert_eq!(tab_ids(&layout), [vec!["a", "b"], vec!["c"]]);
    let root = as_split(&layout.root);
    assert_eq!((root.id.as_str(), root.axis, root.second.id()), ("s2", SplitAxis::Column, "n"));
}

#[test]
fn a_tab_moves_within_its_pane_or_to_another_which_then_has_focus() {
    let reordered = apply(two_panes(), &[move_to("a", "left", 1)]);
    assert_eq!(tab_ids(&reordered), [vec!["b", "a"], vec!["c"]]);
    let moved = apply(two_panes(), &[move_to("a", "right", 0)]);
    assert_eq!(tab_ids(&moved), [vec!["b"], vec!["a", "c"]]);
    assert_eq!(moved.active_pane_id, "right");
}

#[test]
fn moving_a_panes_only_tab_within_it_keeps_the_pane() {
    let layout = two_panes();
    assert_eq!(tab_ids(&apply(layout.clone(), &[move_to("c", "right", 0)])), tab_ids(&layout));
}

#[test]
fn moving_a_panes_only_tab_elsewhere_removes_the_pane() {
    let layout = apply(two_panes(), &[move_to("c", "left", 0)]);
    assert_eq!(as_pane(&layout.root).id, "left");
    assert_eq!(tab_ids(&layout), [["c", "a", "b"]]);
}

#[test]
fn a_resize_stays_within_bounds() {
    assert_eq!(as_split(&apply(two_panes(), &[resize("s", 2.0)]).root).ratio, 0.95);
    assert_eq!(as_split(&apply(two_panes(), &[resize("s", 0.3)]).root).ratio, 0.3);
}

// Not in the TypeScript suite: JSON can't carry these, but a client's own arithmetic can make them.
#[test]
fn a_resize_to_no_number_at_all_is_one_to_the_middle() {
    assert_eq!(as_split(&apply(two_panes(), &[resize("s", f64::NAN)]).root).ratio, 0.5);
    assert_eq!(as_split(&apply(two_panes(), &[resize("s", f64::INFINITY)]).root).ratio, 0.5);
}

#[test]
fn a_new_threads_tab_becomes_the_threads_or_gives_way_to_a_tab_already_showing_it() {
    let base = apply(single_pane_layout("p", thread("a")), &[open(draft("n"), None)]);
    assert_eq!(as_pane(&apply(base.clone(), &[retarget("n", "t-new")]).root).tabs, [thread("a"), thread_of("n", "t-new")]);
    let yielded = apply(base, &[retarget("n", "t-a")]);
    assert_eq!(tab_ids(&yielded), [["a"]]);
}

#[test]
fn applying_an_edit_twice_leaves_what_applying_it_once_did() {
    let edits = [
        open(thread("x"), Some("right")),
        close("b"),
        move_to("a", "right", 1),
        split(thread("b"), "right", PaneEdge::Bottom, "n", "s2"),
        split(draft("x"), "left", PaneEdge::Left, "n", "s2"),
        resize("s", 0.7),
    ];
    for edit in edits {
        let once = apply(two_panes(), std::slice::from_ref(&edit));
        assert_eq!(apply(once.clone(), std::slice::from_ref(&edit)), once, "{edit:?}");
    }
}

#[test]
fn edits_naming_what_isnt_there_change_nothing() {
    let layout = two_panes();
    let edits = [
        activate("gone"),
        close("gone"),
        LayoutEdit::FocusPane { pane_id: "gone".to_owned() },
        move_to("a", "gone", 0),
        split(thread("a"), "gone", PaneEdge::Left, "n", "x"),
    ];
    for edit in edits {
        assert_eq!(apply_layout_edit(&layout, &edit), layout, "{edit:?}");
    }
}

#[test]
fn the_tab_in_view_is_the_focused_panes_active_one() {
    let layout = two_panes();
    assert_eq!(active_tab(&layout), Some(&thread("c")));
    assert_eq!(thread_tab(&layout, "t-b"), Some(&thread("b")));
    assert_eq!(find_pane(&layout, "gone"), None);
}
