import { ChevronDown } from "lucide-react";
import { useEffect, useState } from "react";
import { cn } from "@/lib/class-names";
import { useThreads } from "../../stores/threads-store.ts";
import { ThreadCard, ThreadSlimRow } from "./ThreadRow.tsx";
import { matchesQuery, sectionThreads } from "./thread-presentation.ts";
import { useMinuteClock } from "./use-minute-clock.ts";

const SETTLED_FIRST_PAGE = 10;
const SETTLED_PAGE = 25;
const SETTLED_OPEN_KEY = "kosmos.sidebar.settled-open";

/** Every agent's threads, active ones first and settled ones on a shelf below. */
export function ThreadList({ query }: { readonly query: string }) {
  const { snapshot, loaded, selectedId, select, settle } = useThreads();
  const now = useMinuteClock();
  const [settledOpen, setSettledOpen] = useState(() => remembered(SETTLED_OPEN_KEY) !== "false");
  const [settledShown, setSettledShown] = useState(SETTLED_FIRST_PAGE);
  useEffect(() => void useThreads.getState().load(), []);

  const matching = snapshot.threads.filter((thread) => matchesQuery(thread, query));
  if (matching.length === 0) {
    const message = !loaded || (snapshot.scanning && snapshot.threads.length === 0) ? "Loading threads…" : query ? "No threads found" : "No threads yet";
    return <p className="px-2 py-6 text-center text-xs text-muted-foreground/60">{message}</p>;
  }

  const { active, settled } = sectionThreads(matching);
  // A search looks through everything, so nothing it finds stays folded away.
  const showSettled = settledOpen || query !== "";
  const toggleSettled = () => {
    setSettledOpen(!settledOpen);
    remember(SETTLED_OPEN_KEY, String(!settledOpen));
  };
  return (
    <ul className="flex min-h-full flex-col gap-px pb-2">
      {active.map((thread) => (
        <ThreadCard
          key={thread.id}
          thread={thread}
          selected={thread.id === selectedId}
          now={now}
          onSelect={() => select(thread.id)}
          onToggleSettled={() => settle(thread.id, true)}
        />
      ))}
      {settled.length > 0 && (
        <>
          <li className={cn("mx-0.5 h-8", active.length > 0 && "mt-auto pt-1")}>
            <button
              type="button"
              aria-expanded={showSettled}
              onClick={toggleSettled}
              className="flex h-8 w-full cursor-pointer items-center gap-2 rounded-md px-2 text-left text-xs font-medium text-muted-foreground hover:text-foreground"
            >
              <span>Settled</span>
              <span className="h-px min-w-2 flex-1 bg-sidebar-border/50" />
              <span className="font-normal tabular-nums">{settled.length}</span>
              <ChevronDown className={cn("size-3 transition-transform", !showSettled && "-rotate-90")} />
            </button>
          </li>
          {showSettled &&
            settled.slice(0, settledShown).map((thread) => (
              <ThreadSlimRow
                key={thread.id}
                thread={thread}
                selected={thread.id === selectedId}
                now={now}
                onSelect={() => select(thread.id)}
                onToggleSettled={() => settle(thread.id, false)}
              />
            ))}
          {showSettled && settled.length > settledShown && (
            <li>
              <button
                type="button"
                onClick={() => setSettledShown(settledShown + SETTLED_PAGE)}
                className="flex h-9 w-full cursor-pointer items-center gap-2.5 rounded-md px-2.5 text-left text-sm text-muted-foreground hover:bg-sidebar-accent hover:text-foreground"
              >
                <ChevronDown className="size-4" />
                Show {Math.min(SETTLED_PAGE, settled.length - settledShown)} more
              </button>
            </li>
          )}
        </>
      )}
    </ul>
  );
}

// A per-device preference; without storage the shelf just starts open.
function remembered(key: string): string | null {
  try {
    return localStorage.getItem(key);
  } catch {
    return null;
  }
}

function remember(key: string, value: string): void {
  try {
    localStorage.setItem(key, value);
  } catch {
    // Not remembered this time.
  }
}
