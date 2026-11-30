import type { AgentJob, AgentStatus } from "@kosmos/contracts";
import { Check } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { useAgents } from "../../stores/agents-store.ts";
import { AgentLogo } from "../agents/AgentLogo.tsx";
import { JobTerminal } from "../terminal/JobTerminal.tsx";
import { Button } from "../ui/button.tsx";
import { Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle } from "../ui/dialog.tsx";
import { Spinner } from "../ui/spinner.tsx";
import { agentAction, type JobKind, jobTitle } from "./agent-presentation.ts";

interface JobDialogProps {
  /** The agent whose job is on screen. Kept after closing, so the dialog has something to animate out. */
  readonly agent: AgentStatus | null;
  readonly open: boolean;
  onClose(): void;
}

/** One job at a time, in front of the shelf. Closing it never stops an install or update. */
export function JobDialog({ agent, open, onClose }: JobDialogProps) {
  // Starting the terminal's GPU renderer stalls the page for a few hundred milliseconds, so it waits
  // until the dialog has finished opening instead of freezing it halfway in.
  const [settled, setSettled] = useState(false);
  return (
    <Dialog open={open && agent !== null} onOpenChange={(next) => !next && onClose()} onOpenChangeComplete={setSettled}>
      {agent && <JobDialogContent agent={agent} open={open} settled={settled} onClose={onClose} />}
    </Dialog>
  );
}

interface JobDialogContentProps {
  readonly agent: AgentStatus;
  readonly open: boolean;
  /** Finished opening, so the terminal can start. */
  readonly settled: boolean;
  onClose(): void;
}

function JobDialogContent({ agent, open, settled, onClose }: JobDialogContentProps) {
  const starting = useAgents((state) => state.starting.has(agent.id));
  // Before the server answers there's no job yet, so the requested action says what's coming.
  const job = starting ? null : agent.job;
  const kind: JobKind | undefined = job?.kind ?? jobKindOf(agentAction(agent)?.kind);
  const running = job === null || job.phase === "running";
  useContinueToSignIn(agent, open);
  return (
    <DialogContent className="gap-0 p-0 sm:max-w-4xl">
      <DialogHeader className="flex-row items-center gap-3 p-4 pr-12">
        <AgentLogo agentId={agent.id} size={28} />
        <div className="min-w-0">
          <DialogTitle>{kind ? jobTitle(kind, agent.name) : agent.name}</DialogTitle>
          <DialogDescription className="mt-1 truncate font-mono text-xs" title={job?.command}>
            {job ? `$ ${job.command}` : "Starting…"}
          </DialogDescription>
        </div>
      </DialogHeader>
      {/* Tall enough for a sign-in QR code (~34 rows), but never taller than the window allows. */}
      <div className="h-[min(32rem,calc(100vh-13rem))] border-y bg-muted">
        {job && settled ? (
          <JobTerminal agentId={agent.id} job={job} />
        ) : (
          <div className="flex h-full items-center justify-center">
            <Spinner label="Starting" />
          </div>
        )}
      </div>
      <DialogFooter className="mx-0 mb-0 items-center border-t-0 sm:justify-between">
        <JobStatus job={job} cancellable={kind === "signIn"} />
        <div className="flex gap-2">
          {running && kind === "signIn" && (
            <Button variant="ghost" aria-disabled={job === null} onClick={() => useAgents.getState().cancelJob(agent.id)}>
              Cancel
            </Button>
          )}
          <Button variant={running ? "secondary" : "default"} onClick={onClose}>
            {running ? "Close" : "Done"}
          </Button>
        </div>
      </DialogFooter>
    </DialogContent>
  );
}

function JobStatus({ job, cancellable }: { readonly job: AgentJob | null; readonly cancellable: boolean }) {
  if (job === null || job.phase === "running") {
    // Installs and updates are never interrupted: a half-replaced agent is worse than waiting.
    return cancellable ? <span /> : <span className="text-xs text-muted-foreground">Keeps running if you close this</span>;
  }
  if (job.phase === "succeeded") {
    return (
      <span className="flex items-center gap-1.5 text-xs font-medium text-success-foreground">
        <Check aria-hidden className="size-3.5" />
        Done
      </span>
    );
  }
  if (job.phase === "cancelled") return <span className="text-xs text-muted-foreground">Cancelled</span>;
  const code = job.exitCode === null ? "" : ` (exit ${job.exitCode})`;
  return <span className="text-xs text-destructive-foreground">Failed{code}</span>;
}

/**
 * Setup is one flow: once an install or update leaves the agent signed out, sign-in starts in the
 * same dialog. Only while it's open; a closed dialog leaves the next step on the card.
 */
function useContinueToSignIn(agent: AgentStatus, open: boolean): void {
  const continuedFrom = useRef<string | null>(null);
  const job = agent.job;
  const finishedSetup = job !== null && job.phase === "succeeded" && job.kind !== "signIn";
  const needsSignIn = agent.readiness === "signIn" && !agent.checking;
  useEffect(() => {
    if (!open || !finishedSetup || !needsSignIn || continuedFrom.current === job.id) return;
    continuedFrom.current = job.id;
    void useAgents.getState().runJob(agent.id, "signIn");
  }, [agent.id, open, finishedSetup, needsSignIn, job?.id]);
}

function jobKindOf(action: string | undefined): JobKind | undefined {
  return action === "install" || action === "update" || action === "signIn" ? action : undefined;
}
