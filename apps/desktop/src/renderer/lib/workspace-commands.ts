import { activeTab, activeWorkspace, findPane, type LayoutEdit, type PaneEdge, type Tab } from "@kosmos/contracts";
import { useChats } from "../stores/chat-store.ts";
import { newThreadDraft, useDrafts } from "../stores/drafts-store.ts";
import { useWorkspaces } from "../stores/workspaces-store.ts";

/*
 * What the user does to the workspace in view, as layout edits. Ids for anything new are made here,
 * so the edit means the same to this window and to the server.
 */

/** Edits the workspace in view. */
export function editLayout(edit: LayoutEdit): void {
  const workspace = activeWorkspace(useWorkspaces.getState().snapshot);
  if (workspace) editWorkspace(workspace.path, edit);
}

/** Edits that workspace, in view or not: work that finishes later lands where it began. */
export function editWorkspace(path: string, edit: LayoutEdit): void {
  useWorkspaces.getState().change({ type: "edit", path, edit });
}

export function newThreadTab(): Tab {
  return { id: crypto.randomUUID(), kind: "newThread" };
}

/** Opens a new-thread tab in the pane, or in the active one. */
export function openNewThread(paneId: string | null = null): void {
  editLayout({ type: "open", tab: newThreadTab(), paneId });
}

/**
 * Shows the thread: where it's already open, or in the pane (the active one when null). A blank
 * new-thread tab in view there gives its place to it, as a browser's new tab does to the page opened.
 */
export function openThread(threadId: string, paneId: string | null = null): void {
  const blank = blankTabInView(paneId);
  if (blank) editLayout({ type: "retarget", tabId: blank.id, threadId });
  else editLayout({ type: "open", tab: { id: crypto.randomUUID(), kind: "thread", threadId }, paneId });
}

/** The pane's tab in view, when it's a new thread nothing has been typed into. */
function blankTabInView(paneId: string | null): Tab | undefined {
  const workspace = activeWorkspace(useWorkspaces.getState().snapshot);
  const pane = workspace && findPane(workspace.layout, paneId ?? workspace.layout.activePaneId);
  const tab = pane?.tabs.find((candidate) => candidate.id === pane.activeTabId);
  if (tab?.kind !== "newThread") return undefined;
  const key = newThreadDraft(tab.id);
  return useDrafts.getState().drafts[key] || useChats.getState().starting[key] ? undefined : tab;
}

/** Puts the tab, moved or new, in a new pane on that edge of `paneId`. */
export function splitPane(paneId: string, edge: PaneEdge, tab: Tab = newThreadTab()): void {
  editLayout({ type: "split", tab, paneId, edge, newPaneId: crypto.randomUUID(), splitId: crypto.randomUUID() });
}

/** Closes the tab; what was typed into a thread never started goes with it. */
export function closeTab(tab: Tab): void {
  editLayout({ type: "close", tabId: tab.id });
  if (tab.kind === "newThread") useDrafts.getState().clear(newThreadDraft(tab.id));
}

export function closeActiveTab(): void {
  const workspace = activeWorkspace(useWorkspaces.getState().snapshot);
  const tab = workspace && activeTab(workspace.layout);
  if (tab) closeTab(tab);
}
