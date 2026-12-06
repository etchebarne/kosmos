import { IDLE_CHAT_STATE } from "@kosmos/contracts";
import { editWorkspace } from "../../lib/workspace-commands.ts";
import { useAgents } from "../../stores/agents-store.ts";
import { type OutgoingMessage, useChats } from "../../stores/chat-store.ts";
import { newThreadDraft, useDrafts } from "../../stores/drafts-store.ts";
import { useSettings } from "../../stores/settings-store.ts";
import { History } from "lucide-react";
import { useState } from "react";
import { useThreadPicker } from "../../stores/thread-picker-store.ts";
import { Composer } from "../composer/Composer.tsx";
import { Button } from "../ui/button.tsx";
import { BranchMenu } from "../composer/BranchMenu.tsx";
import { Centered, COLUMN } from "./chat-layout.tsx";
import { greeting } from "./greeting.ts";
import { UserMessage } from "./MessageItems.tsx";

interface NewThreadViewProps {
  readonly tabId: string;
  /** The workspace the tab is in, whose folder the thread starts in. */
  readonly workspace: { readonly path: string; readonly name: string };
}

/** A tab for starting a thread; once the first message starts one, the tab becomes that thread's. */
export function NewThreadView({ tabId, workspace }: NewThreadViewProps) {
  const chat = useSettings((state) => state.settings?.chat);
  const agents = useAgents((state) => state.agents);
  const draftKey = newThreadDraft(tabId);
  const starting = useChats((state) => state.starting[draftKey]);
  const startError = useChats((state) => state.startErrors[draftKey]);
  // Picked once, so the question doesn't change under the user while the tab is open.
  const [question] = useState(() => greeting(new Date(), tabId));
  if (!chat) return null;
  const agent = agents.find((candidate) => candidate.id === chat.agent);

  const start = async (message: OutgoingMessage) => {
    const draft = useDrafts.getState().drafts[draftKey];
    const threadId = await useChats.getState().start(draftKey, { ...message, agentId: chat.agent, cwd: workspace.path });
    if (threadId) editWorkspace(workspace.path, { type: "retarget", tabId, threadId });
    // Nothing typed is lost to a session that wouldn't start.
    else if (draft) useDrafts.getState().restore(draftKey, draft);
  };

  if (starting) {
    return (
      <div className="flex min-h-0 flex-1 flex-col">
        <div className={`${COLUMN} flex flex-col gap-3 pt-6`}>
          <UserMessage item={starting} />
          <p className="py-1 text-sm select-none">
            <span className="shimmer-text">Starting</span>
          </p>
        </div>
      </div>
    );
  }
  return (
    <Centered>
      <div className={`${COLUMN} flex flex-col gap-6`}>
        <h1 className="text-center text-heading font-medium tracking-tight select-none">{question}</h1>
        {startError && <p role="alert" className="text-center text-sm text-destructive-foreground">{startError}</p>}
        <Composer
          draftKey={draftKey}
          agentId={chat.agent}
          cwd={workspace.path}
          canChangeAgent
          running={false}
          usage={IDLE_CHAT_STATE.usage}
          blocked={agent?.readiness === "ready" ? null : `${agent?.name ?? chat.agent} isn't ready; pick another agent or set it up in Settings`}
          workspace={
            <>
              <BranchMenu cwd={workspace.path} disabled={false} />
              <ResumeThreadButton />
            </>
          }
          onSend={(message) => void start(message)}
          onStop={() => undefined}
        />
      </div>
    </Centered>
  );
}

/** At the end of the composer's folder row: instead of starting a thread here, carry on with an earlier one. */
function ResumeThreadButton() {
  return (
    <Button variant="ghost" size="sm" onClick={() => useThreadPicker.getState().show()} className="ml-auto min-w-0 px-2 text-muted-foreground">
      <History />
      <span className="truncate">Resume a thread</span>
    </Button>
  );
}
