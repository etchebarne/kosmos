import type { FollowUp } from "@kosmos/contracts";

/** What the composer's one button does right now. */
export type PrimaryAction = "send" | FollowUp | "stop" | "resume" | "answer";

export interface ComposerSituation {
  /** An agent's question is open, and the composer answers it. */
  readonly answering: boolean;
  readonly running: boolean;
  /** There's something written or attached. */
  readonly hasContent: boolean;
  readonly queueHeld: boolean;
  /** What a message does to the running turn. */
  readonly followUp: FollowUp;
}

/**
 * A running turn is stopped unless there's something to say, which steers it or queues behind it.
 * With nothing to say and a queue waiting, the button lets the queue go on.
 */
export function primaryAction({ answering, running, hasContent, queueHeld, followUp }: ComposerSituation): PrimaryAction {
  if (answering) return "answer";
  if (running) return hasContent ? followUp : "stop";
  return queueHeld && !hasContent ? "resume" : "send";
}

/** The follow-up a message gets: the user's usual one, or the other while the modifier is held. */
export function followUpFor(usual: FollowUp, alternate: boolean): FollowUp {
  if (!alternate) return usual;
  return usual === "steer" ? "queue" : "steer";
}
