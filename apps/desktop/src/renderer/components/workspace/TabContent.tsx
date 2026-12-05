import type { Tab, Workspace } from "@kosmos/contracts";
import { NewThreadView } from "../chat/NewThreadView.tsx";
import { ThreadView } from "../chat/ThreadView.tsx";

/** What a tab shows, by its kind. */
export function TabContent({ tab, workspace }: { readonly tab: Tab; readonly workspace: Workspace }) {
  switch (tab.kind) {
    case "thread":
      return <ThreadView threadId={tab.threadId} />;
    case "newThread":
      return <NewThreadView tabId={tab.id} workspace={workspace} />;
  }
}
