import type { AgentId, AgentJob } from "@kosmos/contracts";
import { FitAddon } from "@xterm/addon-fit";
import { WebglAddon } from "@xterm/addon-webgl";
import { Terminal } from "@xterm/xterm";
import "@xterm/xterm/css/xterm.css";
import { useEffect, useRef } from "react";
import { serverClient, type ServerClient } from "../../lib/server.ts";
import { useAgents } from "../../stores/agents-store.ts";
import { followAppTheme, terminalTheme } from "./terminal-theme.ts";

const TERMINAL_FONT = '"Geist Mono Variable", monospace';

interface JobTerminalProps {
  readonly agentId: AgentId;
  readonly job: AgentJob;
}

/** A live view of one job's terminal; keystrokes go straight to the job's process. */
export function JobTerminal({ agentId, job }: JobTerminalProps) {
  const container = useRef<HTMLDivElement>(null);

  // Mount once per job: the snapshot seeds the screen, then output follows the store.
  useEffect(() => {
    const element = container.current;
    if (!element) return;
    return mountTerminal(element, agentId, job);
  }, [agentId, job.id]);

  // Inline-size containment: the terminal fits itself to this box, so the box must never size
  // itself from the terminal, or each fit widens the box and the next fit follows it forever.
  // Padding sits outside the measured box: the fit addon sizes the terminal to its parent's width.
  return (
    <div className="h-full py-2 pr-4 pl-3">
      <div ref={container} className="h-full overflow-hidden [contain:inline-size]" />
    </div>
  );
}

function mountTerminal(element: HTMLElement, agentId: AgentId, job: AgentJob): () => void {
  // The store's copy, not the prop: output may have streamed in since this render.
  const seeded = latestJob(agentId, job.id) ?? job;
  const terminal = createTerminal(seeded);
  const replay = createReplayGate(terminal);
  replay.write(seeded.output);
  const fit = new FitAddon();
  terminal.loadAddon(fit);
  const cleanups: Array<() => void> = [
    () => terminal.dispose(),
    followAppTheme(terminal),
    followOutput(terminal, replay, agentId, seeded),
  ];
  let disposed = false;

  void terminalFontReady().then(() => {
    // Checked before opening: a terminal torn down while the font loaded must not attach itself.
    if (disposed) return;
    terminal.open(element);
    attachGpuRenderer(terminal);
    fit.fit();
    if (job.phase === "running") terminal.focus();
    const observer = new ResizeObserver(() => fit.fit());
    observer.observe(element);
    cleanups.push(() => observer.disconnect());
  });
  void serverClient().then((client) => {
    if (!disposed) cleanups.push(connectJob(terminal, replay, client, agentId));
  });

  return () => {
    disposed = true;
    // Reverse order: listeners and observers go before the terminal they touch.
    cleanups.toReversed().forEach((cleanup) => cleanup());
  };
}

function createTerminal(job: AgentJob): Terminal {
  return new Terminal({
    fontFamily: TERMINAL_FONT,
    fontSize: 12,
    // Block characters must touch across rows, or QR codes and progress bars come out striped.
    lineHeight: 1,
    cursorBlink: job.phase === "running",
    theme: terminalTheme(),
    scrollback: 5_000,
  });
}

interface ReplayGate {
  /** Re-draws output the job already printed. Queued in order, so streamed chunks land after it. */
  write(output: string): void;
  /** False while a replay is still being parsed. */
  readonly live: boolean;
}

/**
 * Old output holds the queries the job asked when it first ran (device attributes, cursor
 * position). Parsing it again makes xterm answer them again, and those answers would reach the
 * job as typed input, landing in whatever prompt is focused.
 */
function createReplayGate(terminal: Terminal): ReplayGate {
  let pending = 0;
  return {
    write: (output) => {
      pending += 1;
      terminal.write(output, () => {
        pending -= 1;
      });
    },
    get live() {
      return pending === 0;
    },
  };
}

/**
 * The WebGL renderer draws block and box characters itself (`customGlyphs`), so a QR code made of
 * ▀ ▄ █ lines up exactly instead of depending on the font's versions. If the GPU context is lost,
 * dropping the addon falls back to the DOM renderer.
 */
function attachGpuRenderer(terminal: Terminal): void {
  try {
    const webgl = new WebglAddon();
    webgl.onContextLoss(() => webgl.dispose());
    terminal.loadAddon(webgl);
  } catch {
    // No WebGL here; the DOM renderer still works, with font-drawn block characters.
  }
}

/** xterm measures glyphs once at open; measuring a fallback font misaligns every cell. */
async function terminalFontReady(): Promise<void> {
  await document.fonts.load(`12px ${TERMINAL_FONT}`).catch(() => undefined);
}

function latestJob(agentId: AgentId, jobId: string): AgentJob | null {
  const job = useAgents.getState().agents.find((agent) => agent.id === agentId)?.job ?? null;
  return job?.id === jobId ? job : null;
}

/**
 * Writes whatever the store's copy of the job gained since the last write. The store has been
 * subscribed since the app connected, so nothing streams past a terminal that mounts late.
 */
function followOutput(terminal: Terminal, replay: ReplayGate, agentId: AgentId, seeded: AgentJob): () => void {
  let written = seeded.outputStart + seeded.output.length;
  return useAgents.subscribe(() => {
    const job = latestJob(agentId, seeded.id);
    if (!job) return;
    const end = job.outputStart + job.output.length;
    if (end <= written) return;
    if (job.outputStart > written) {
      // The server dropped output we never drew; its snapshot is the best picture left.
      terminal.reset();
      replay.write(job.output);
    } else {
      terminal.write(job.output.slice(written - job.outputStart));
    }
    written = end;
  });
}

/** Sends the user's keystrokes, and xterm's replies to live queries, and the terminal's size to the job. */
function connectJob(terminal: Terminal, replay: ReplayGate, client: ServerClient, agentId: AgentId): () => void {
  const input = terminal.onData((data) => {
    if (replay.live) void client.call("agents.writeJobInput", { agentId, data });
  });
  const resize = terminal.onResize(({ cols, rows }) => void client.call("agents.resizeJob", { agentId, cols, rows }));
  return () => {
    input.dispose();
    resize.dispose();
  };
}
