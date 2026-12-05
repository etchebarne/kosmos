import { describe, expect, test } from "vitest";
import { applyLayoutEdit, type Layout, type LayoutEdit, layoutPanes, paneOfTab, singlePaneLayout, type Tab } from "../src/layout.ts";
import { applyWorkspacesChange, type WorkspacesSnapshot } from "../src/workspaces.ts";

const thread = (id: string, threadId = `t-${id}`): Tab => ({ id, kind: "thread", threadId });
const draft = (id: string): Tab => ({ id, kind: "newThread" });

function apply(layout: Layout, ...edits: LayoutEdit[]): Layout {
  return edits.reduce(applyLayoutEdit, layout);
}

/** Two panes side by side: `left` holding a and b, `right` holding c. */
function twoPanes(): Layout {
  return apply(
    singlePaneLayout("left", thread("a")),
    { type: "open", tab: thread("b"), paneId: null },
    { type: "split", tab: thread("c"), paneId: "left", edge: "right", newPaneId: "right", splitId: "s" },
  );
}

const tabIds = (layout: Layout) => layoutPanes(layout.root).map((pane) => pane.tabs.map((tab) => tab.id));

describe("layout edits", () => {
  test("a tab opens after the active one and takes focus", () => {
    const layout = apply(singlePaneLayout("p", thread("a")), { type: "open", tab: thread("b"), paneId: null }, { type: "activate", tabId: "a" }, { type: "open", tab: draft("c"), paneId: null });
    expect(tabIds(layout)).toEqual([["a", "c", "b"]]);
    expect(paneOfTab(layout, "c")?.activeTabId).toBe("c");
  });

  test("a thread already open anywhere is shown where it is, not opened twice", () => {
    const layout = apply(twoPanes(), { type: "open", tab: thread("other", "t-a"), paneId: "right" });
    expect(tabIds(layout)).toEqual([["a", "b"], ["c"]]);
    expect(layout.activePaneId).toBe("left");
    expect(paneOfTab(layout, "a")?.activeTabId).toBe("a");
  });

  test("closing the active tab activates the one after it, else the one before", () => {
    const base = apply(singlePaneLayout("p", thread("a")), { type: "open", tab: thread("b"), paneId: null }, { type: "open", tab: thread("c"), paneId: null }, { type: "activate", tabId: "b" });
    expect(apply(base, { type: "close", tabId: "b" }).root).toMatchObject({ activeTabId: "c" });
    expect(apply(base, { type: "activate", tabId: "c" }, { type: "close", tabId: "c" }).root).toMatchObject({ activeTabId: "b" });
  });

  test("the last pane stays when emptied; any other goes, its sibling taking focus", () => {
    expect(apply(singlePaneLayout("p", thread("a")), { type: "close", tabId: "a" }).root).toEqual({ kind: "pane", id: "p", tabs: [], activeTabId: null });
    const closed = apply(twoPanes(), { type: "close", tabId: "c" });
    expect(closed.root).toMatchObject({ kind: "pane", id: "left" });
    expect(closed.activePaneId).toBe("left");
  });

  test("a split puts the tab in a new pane on that edge, moving it out of its own", () => {
    const layout = apply(twoPanes(), { type: "split", tab: thread("b"), paneId: "right", edge: "top", newPaneId: "top", splitId: "s2" });
    expect(tabIds(layout)).toEqual([["a"], ["b"], ["c"]]);
    expect(layout.root).toMatchObject({ axis: "row", second: { kind: "split", axis: "column", first: { id: "top" }, second: { id: "right" } } });
    expect(layout.activePaneId).toBe("top");
  });

  test("a pane can't be split off its only tab", () => {
    const layout = twoPanes();
    expect(apply(layout, { type: "split", tab: thread("c"), paneId: "right", edge: "left", newPaneId: "n", splitId: "s2" })).toEqual(layout);
  });

  test("splitting away a pane's only tab into another pane removes the emptied one", () => {
    const layout = apply(twoPanes(), { type: "split", tab: thread("c"), paneId: "left", edge: "bottom", newPaneId: "n", splitId: "s2" });
    expect(tabIds(layout)).toEqual([["a", "b"], ["c"]]);
    expect(layout.root).toMatchObject({ kind: "split", id: "s2", axis: "column", second: { id: "n" } });
  });

  test("a tab moves within its pane, or to another, which then has focus", () => {
    const reordered = apply(twoPanes(), { type: "move", tabId: "a", paneId: "left", index: 1 });
    expect(tabIds(reordered)).toEqual([["b", "a"], ["c"]]);
    const moved = apply(twoPanes(), { type: "move", tabId: "a", paneId: "right", index: 0 });
    expect(tabIds(moved)).toEqual([["b"], ["a", "c"]]);
    expect(moved.activePaneId).toBe("right");
  });

  test("moving a pane's only tab within it keeps the pane", () => {
    const layout = twoPanes();
    expect(tabIds(apply(layout, { type: "move", tabId: "c", paneId: "right", index: 0 }))).toEqual(tabIds(layout));
  });

  test("moving a pane's only tab elsewhere removes the pane", () => {
    const layout = apply(twoPanes(), { type: "move", tabId: "c", paneId: "left", index: 0 });
    expect(layout.root).toMatchObject({ kind: "pane", id: "left" });
    expect(tabIds(layout)).toEqual([["c", "a", "b"]]);
  });

  test("a resize stays within bounds", () => {
    expect(apply(twoPanes(), { type: "resize", splitId: "s", ratio: 2 }).root).toMatchObject({ ratio: 0.95 });
    expect(apply(twoPanes(), { type: "resize", splitId: "s", ratio: 0.3 }).root).toMatchObject({ ratio: 0.3 });
  });

  test("a new thread's tab becomes the thread's, or gives way to a tab already showing it", () => {
    const base = apply(singlePaneLayout("p", thread("a")), { type: "open", tab: draft("n"), paneId: null });
    expect(apply(base, { type: "retarget", tabId: "n", threadId: "t-new" }).root).toMatchObject({ tabs: [thread("a"), thread("n", "t-new")] });
    const yielded = apply(base, { type: "retarget", tabId: "n", threadId: "t-a" });
    expect(tabIds(yielded)).toEqual([["a"]]);
  });

  test.each<LayoutEdit>([
    { type: "open", tab: thread("x"), paneId: "right" },
    { type: "close", tabId: "b" },
    { type: "move", tabId: "a", paneId: "right", index: 1 },
    { type: "split", tab: thread("b"), paneId: "right", edge: "bottom", newPaneId: "n", splitId: "s2" },
    { type: "split", tab: draft("x"), paneId: "left", edge: "left", newPaneId: "n", splitId: "s2" },
    { type: "resize", splitId: "s", ratio: 0.7 },
  ])("applying $type twice leaves what applying it once did", (edit) => {
    const once = apply(twoPanes(), edit);
    expect(apply(once, edit)).toEqual(once);
  });

  test("edits naming what isn't there change nothing", () => {
    const layout = twoPanes();
    for (const edit of [
      { type: "activate", tabId: "gone" },
      { type: "close", tabId: "gone" },
      { type: "focusPane", paneId: "gone" },
      { type: "move", tabId: "a", paneId: "gone", index: 0 },
      { type: "split", tab: thread("a"), paneId: "gone", edge: "left", newPaneId: "n", splitId: "x" },
    ] satisfies LayoutEdit[]) {
      expect(applyLayoutEdit(layout, edit)).toEqual(layout);
    }
  });
});

const workspace = (path: string) => ({ path, name: path, layout: singlePaneLayout(`${path}-p`, draft(`${path}-t`)) });
const paths = (next: WorkspacesSnapshot) => next.workspaces.map((candidate) => candidate.path);

describe("workspaces changes", () => {
  const snapshot: WorkspacesSnapshot = { workspaces: [workspace("a"), workspace("b"), workspace("c")], activePath: "b" };

  test("closing the active workspace hands focus to the next, else the previous", () => {
    expect(applyWorkspacesChange(snapshot, { type: "close", path: "b" })).toMatchObject({ activePath: "c" });
    expect(applyWorkspacesChange({ ...snapshot, activePath: "c" }, { type: "close", path: "c" })).toMatchObject({ activePath: "b" });
    expect(applyWorkspacesChange({ workspaces: [workspace("a")], activePath: "a" }, { type: "close", path: "a" })).toEqual({ workspaces: [], activePath: null });
  });

  test("a workspace moves to its new place", () => {
    expect(paths(applyWorkspacesChange(snapshot, { type: "move", path: "a", index: 2 }))).toEqual(["b", "c", "a"]);
    expect(paths(applyWorkspacesChange(snapshot, { type: "move", path: "c", index: 0 }))).toEqual(["c", "a", "b"]);
  });

  test("an edit changes only its own workspace's layout", () => {
    const next = applyWorkspacesChange(snapshot, { type: "edit", path: "a", edit: { type: "close", tabId: "a-t" } });
    expect(next.workspaces[0]!.layout.root).toMatchObject({ tabs: [] });
    expect(next.workspaces[1]).toBe(snapshot.workspaces[1]);
  });

  test("a change to a workspace that isn't open changes nothing", () => {
    expect(applyWorkspacesChange(snapshot, { type: "activate", path: "gone" })).toBe(snapshot);
  });
});
