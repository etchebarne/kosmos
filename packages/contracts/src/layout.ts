import { z } from "zod";

/** What a tab shows. Threads for now; terminals and other tools join this union as they arrive. */
export const TabSchema = z.discriminatedUnion("kind", [
  z.object({ id: z.string(), kind: z.literal("thread"), threadId: z.string() }),
  /** The start of a thread that doesn't exist yet; it becomes a thread tab once its first message starts one. */
  z.object({ id: z.string(), kind: z.literal("newThread") }),
]);
export type Tab = z.infer<typeof TabSchema>;

/** A row of tabs and the one of them in view. */
export const PaneSchema = z.object({
  kind: z.literal("pane"),
  id: z.string(),
  tabs: z.array(TabSchema),
  /** Null only while the pane has no tabs. */
  activeTabId: z.string().nullable(),
});
export type Pane = z.infer<typeof PaneSchema>;

/** `row` sets the two sides next to each other, `column` one above the other. */
export const SplitAxisSchema = z.enum(["row", "column"]);
export type SplitAxis = z.infer<typeof SplitAxisSchema>;

/** Two parts sharing one space; `ratio` is the first one's share of it. */
export interface Split {
  kind: "split";
  id: string;
  axis: SplitAxis;
  ratio: number;
  first: PaneNode;
  second: PaneNode;
}
export type PaneNode = Pane | Split;

export const PaneNodeSchema: z.ZodType<PaneNode> = z.lazy(() => z.union([PaneSchema, SplitSchema]));

const SplitSchema = z.object({
  kind: z.literal("split"),
  id: z.string(),
  axis: SplitAxisSchema,
  ratio: z.number().gt(0).lt(1),
  first: PaneNodeSchema,
  second: PaneNodeSchema,
});

/** How a workspace is laid out: panes split into a tree, and the one that has focus. */
export const LayoutSchema = z.object({
  root: PaneNodeSchema,
  activePaneId: z.string(),
});
export type Layout = z.infer<typeof LayoutSchema>;

/** The side of a pane a tab is dropped on, which becomes a new pane there. */
export const PaneEdgeSchema = z.enum(["left", "right", "top", "bottom"]);
export type PaneEdge = z.infer<typeof PaneEdgeSchema>;

/**
 * One change to a layout. Ids for anything new come with the edit, so the client that made it and
 * the server that keeps it build the same layout. Applying an edit twice leaves what applying it
 * once did, so a client can lay its unconfirmed edits over a snapshot that already holds some.
 */
export const LayoutEditSchema = z.discriminatedUnion("type", [
  /** Shows the tab in the pane, or in the active pane when null; a thread already open anywhere is shown where it is. */
  z.object({ type: z.literal("open"), tab: TabSchema, paneId: z.string().nullable() }),
  z.object({ type: z.literal("activate"), tabId: z.string() }),
  z.object({ type: z.literal("focusPane"), paneId: z.string() }),
  /** A pane left without tabs goes too, unless it's the last one. */
  z.object({ type: z.literal("close"), tabId: z.string() }),
  /** To `index` among the pane's tabs, counted once the tab has left wherever it was. */
  z.object({ type: z.literal("move"), tabId: z.string(), paneId: z.string(), index: z.number().int().nonnegative() }),
  /** Puts the tab, moved or new, in a new pane on that edge of `paneId`. */
  z.object({ type: z.literal("split"), tab: TabSchema, paneId: z.string(), edge: PaneEdgeSchema, newPaneId: z.string(), splitId: z.string() }),
  z.object({ type: z.literal("resize"), splitId: z.string(), ratio: z.number() }),
  /** A new thread's tab, once the thread exists. */
  z.object({ type: z.literal("retarget"), tabId: z.string(), threadId: z.string() }),
]);
export type LayoutEdit = z.infer<typeof LayoutEditSchema>;

/** Neither side of a split gets less than this share, however it was dragged. */
const MIN_RATIO = 0.05;

/** A layout of one pane holding one tab. */
export function singlePaneLayout(paneId: string, tab: Tab): Layout {
  return { root: { kind: "pane", id: paneId, tabs: [tab], activeTabId: tab.id }, activePaneId: paneId };
}

/** Every pane, first to last as they read on screen. */
export function layoutPanes(node: PaneNode): Pane[] {
  return node.kind === "pane" ? [node] : [...layoutPanes(node.first), ...layoutPanes(node.second)];
}

export function findPane(layout: Layout, paneId: string): Pane | undefined {
  return layoutPanes(layout.root).find((pane) => pane.id === paneId);
}

/** The pane holding the tab. */
export function paneOfTab(layout: Layout, tabId: string): Pane | undefined {
  return layoutPanes(layout.root).find((pane) => pane.tabs.some((tab) => tab.id === tabId));
}

/** The tab showing that thread, wherever it is. */
export function threadTab(layout: Layout, threadId: string): Tab | undefined {
  return layoutPanes(layout.root)
    .flatMap((pane) => pane.tabs)
    .find((tab) => tab.kind === "thread" && tab.threadId === threadId);
}

/** The tab in view in the pane that has focus. */
export function activeTab(layout: Layout): Tab | undefined {
  const pane = findPane(layout, layout.activePaneId);
  return pane?.tabs.find((tab) => tab.id === pane.activeTabId);
}

/** The layout with the edit applied; the single definition of what each edit means. */
export function applyLayoutEdit(layout: Layout, edit: LayoutEdit): Layout {
  switch (edit.type) {
    case "open":
      return openTab(layout, edit.tab, edit.paneId);
    case "activate":
      return activateTab(layout, edit.tabId);
    case "focusPane":
      return findPane(layout, edit.paneId) ? { ...layout, activePaneId: edit.paneId } : layout;
    case "close":
      return closeTab(layout, edit.tabId);
    case "move":
      return moveTab(layout, edit.tabId, edit.paneId, edit.index);
    case "split":
      return splitPane(layout, edit);
    case "resize":
      return { ...layout, root: mapSplit(layout.root, edit.splitId, (split) => ({ ...split, ratio: clampRatio(edit.ratio) })) };
    case "retarget":
      return retargetTab(layout, edit.tabId, edit.threadId);
  }
}

function openTab(layout: Layout, tab: Tab, paneId: string | null): Layout {
  const shown = shownTab(layout, tab);
  if (shown) return activateTab(layout, shown.id);
  const pane = findPane(layout, paneId ?? layout.activePaneId) ?? layoutPanes(layout.root)[0]!;
  const after = pane.tabs.findIndex((candidate) => candidate.id === pane.activeTabId);
  const tabs = pane.tabs.toSpliced(after + 1, 0, tab);
  return { root: replacePane(layout.root, { ...pane, tabs, activeTabId: tab.id }), activePaneId: pane.id };
}

/** The tab already in the layout for this one: itself, or another showing the same thread. */
function shownTab(layout: Layout, tab: Tab): Tab | undefined {
  const pane = paneOfTab(layout, tab.id);
  if (pane) return pane.tabs.find((candidate) => candidate.id === tab.id);
  return tab.kind === "thread" ? threadTab(layout, tab.threadId) : undefined;
}

function activateTab(layout: Layout, tabId: string): Layout {
  const pane = paneOfTab(layout, tabId);
  if (!pane) return layout;
  return { root: replacePane(layout.root, { ...pane, activeTabId: tabId }), activePaneId: pane.id };
}

function closeTab(layout: Layout, tabId: string): Layout {
  const pane = paneOfTab(layout, tabId);
  return pane ? withoutTab(layout, pane, tabId) : layout;
}

/** The layout without the tab; its pane goes too once empty, unless it's the only one. */
function withoutTab(layout: Layout, pane: Pane, tabId: string): Layout {
  const index = pane.tabs.findIndex((tab) => tab.id === tabId);
  const tabs = pane.tabs.toSpliced(index, 1);
  if (tabs.length === 0 && layout.root.kind === "split") return withoutPane(layout, pane.id);
  // The tab beside it takes its place, the one after it first, as in any tabbed app.
  const activeTabId = pane.activeTabId === tabId ? (tabs[index] ?? tabs[index - 1] ?? null)?.id ?? null : pane.activeTabId;
  return { ...layout, root: replacePane(layout.root, { ...pane, tabs, activeTabId }) };
}

/** The layout without the pane, its sibling taking the split's place (and focus, if the pane had it). */
function withoutPane(layout: Layout, paneId: string): Layout {
  const sibling = siblingOf(layout.root, paneId);
  if (!sibling) return layout;
  const root = removePane(layout.root, paneId)!;
  const activePaneId = layout.activePaneId === paneId ? layoutPanes(sibling)[0]!.id : layout.activePaneId;
  return { root, activePaneId };
}

function moveTab(layout: Layout, tabId: string, paneId: string, index: number): Layout {
  const source = paneOfTab(layout, tabId);
  if (!source || !findPane(layout, paneId)) return layout;
  const tab = source.tabs.find((candidate) => candidate.id === tabId)!;
  // Leaving another pane can empty and remove that one, never the target.
  const left = source.id === paneId ? layout : withoutTab(layout, source, tabId);
  const target = findPane(left, paneId)!;
  const tabs = target.tabs.filter((candidate) => candidate.id !== tabId).toSpliced(index, 0, tab);
  return { root: replacePane(left.root, { ...target, tabs, activeTabId: tabId }), activePaneId: paneId };
}

function splitPane(layout: Layout, edit: Extract<LayoutEdit, { type: "split" }>): Layout {
  if (findPane(layout, edit.newPaneId) || !findPane(layout, edit.paneId)) return layout;
  const tab = shownTab(layout, edit.tab) ?? edit.tab;
  const source = paneOfTab(layout, tab.id);
  // A pane can't be split off its own only tab: there would be nothing left on the other side.
  if (source?.id === edit.paneId && source.tabs.length === 1) return layout;
  const left = source ? withoutTab(layout, source, tab.id) : layout;
  const added: Pane = { kind: "pane", id: edit.newPaneId, tabs: [tab], activeTabId: tab.id };
  const before = edit.edge === "left" || edit.edge === "top";
  const root = mapNode(left.root, edit.paneId, (target) => ({
    kind: "split",
    id: edit.splitId,
    axis: edit.edge === "left" || edit.edge === "right" ? "row" : "column",
    ratio: 0.5,
    first: before ? added : target,
    second: before ? target : added,
  }));
  return { root, activePaneId: edit.newPaneId };
}

function retargetTab(layout: Layout, tabId: string, threadId: string): Layout {
  const pane = paneOfTab(layout, tabId);
  if (!pane) return layout;
  const shown = threadTab(layout, threadId);
  if (shown && shown.id !== tabId) return activateTab(withoutTab(layout, pane, tabId), shown.id);
  const tabs = pane.tabs.map((tab): Tab => (tab.id === tabId ? { id: tabId, kind: "thread", threadId } : tab));
  return { ...layout, root: replacePane(layout.root, { ...pane, tabs }) };
}

function clampRatio(ratio: number): number {
  return Math.min(1 - MIN_RATIO, Math.max(MIN_RATIO, Number.isFinite(ratio) ? ratio : 0.5));
}

function replacePane(node: PaneNode, pane: Pane): PaneNode {
  return mapNode(node, pane.id, () => pane);
}

/** The tree with the node of that id (pane or split) replaced. */
function mapNode(node: PaneNode, id: string, replace: (node: PaneNode) => PaneNode): PaneNode {
  if (node.id === id) return replace(node);
  if (node.kind === "pane") return node;
  return { ...node, first: mapNode(node.first, id, replace), second: mapNode(node.second, id, replace) };
}

function mapSplit(node: PaneNode, splitId: string, replace: (split: Split) => Split): PaneNode {
  return mapNode(node, splitId, (found) => (found.kind === "split" ? replace(found) : found));
}

/** The other side of the split holding the pane; undefined for the root pane. */
function siblingOf(node: PaneNode, paneId: string): PaneNode | undefined {
  if (node.kind === "pane") return undefined;
  if (node.first.id === paneId) return node.second;
  if (node.second.id === paneId) return node.first;
  return siblingOf(node.first, paneId) ?? siblingOf(node.second, paneId);
}

/** The tree without the pane, the split holding it collapsed into its other side; null when the pane is the root. */
function removePane(node: PaneNode, paneId: string): PaneNode | null {
  if (node.id === paneId) return null;
  if (node.kind === "pane") return node;
  const first = removePane(node.first, paneId);
  const second = removePane(node.second, paneId);
  if (!first) return second;
  if (!second) return first;
  return { ...node, first, second };
}
