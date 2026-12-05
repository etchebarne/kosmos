import { useChats } from "../../stores/chat-store.ts";
import { useThreads } from "../../stores/threads-store.ts";
import { Spinner } from "../ui/spinner.tsx";
import { type ThreadActivity, threadActivity } from "./thread-presentation.ts";

export function useThreadActivity(threadId: string): ThreadActivity {
  const thread = useThreads((state) => state.snapshot.threads.find((candidate) => candidate.id === threadId));
  const chat = useChats((state) => state.chats[threadId]?.state);
  return threadActivity(thread, chat);
}

/** A dot while the agent waits on the user, a spinner while it works; nothing otherwise. */
export function ActivityMark({ activity }: { readonly activity: ThreadActivity }) {
  if (activity === "waiting") return <span role="img" aria-label="Waiting for you" className="size-2 shrink-0 rounded-full bg-warning" />;
  if (activity === "working") return <Spinner label="Working" className="size-3" />;
  return null;
}
