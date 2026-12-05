import { randomUUID } from "node:crypto";
import type { ChatItem, CompactionItem, CompactionTrigger } from "@kosmos/contracts";

/** What an agent says about a compaction: where it stands, and the sizes or reason it gave. */
export interface CompactionReport {
  readonly status: CompactionItem["status"];
  /** Who set it off, for a report that is the first word of it. */
  readonly trigger?: CompactionTrigger;
  readonly before?: number | null;
  readonly after?: number | null;
  readonly detail?: string | null;
  /** The agent's own name for it, where it has one: a history read twice then gives the same item, not another. */
  readonly id?: string;
}

/**
 * A thread's compactions as conversation items. Only one runs at a time, so every report is about
 * that one; a report with none running begins one of the agent's own.
 */
export interface CompactionLog {
  /** Begins one the agent hasn't spoken of yet. */
  begin(trigger: CompactionTrigger): void;
  report(report: CompactionReport): void;
  /** Closes one still running, for a turn that ended without the agent saying how it went. False when none was. */
  settle(status: Exclude<CompactionItem["status"], "running">, detail: string | null): boolean;
}

interface CompactionItems {
  upsert(item: ChatItem): void;
  item(id: string): ChatItem | undefined;
}

export function createCompactionLog(items: CompactionItems, now: () => number): CompactionLog {
  let runningId: string | null = null;

  const running = (): CompactionItem | null => {
    const item = runningId === null ? undefined : items.item(runningId);
    return item?.kind === "compaction" ? item : null;
  };

  const begun = (trigger: CompactionTrigger, id = `compaction-${randomUUID()}`): CompactionItem => {
    runningId = id;
    return { kind: "compaction", id: runningId, createdAt: now(), trigger, status: "running", before: null, after: null, detail: null };
  };

  const report = ({ status, trigger = "agent", before, after, detail, id }: CompactionReport) => {
    const item = running() ?? begun(trigger, id);
    items.upsert({ ...item, status, before: before ?? item.before, after: after ?? item.after, detail: detail ?? item.detail });
    if (status !== "running") runningId = null;
  };

  return {
    begin: (trigger) => void (running() ?? items.upsert(begun(trigger))),
    report,
    settle(status, detail) {
      if (!running()) return false;
      report({ status, detail });
      return true;
    },
  };
}
