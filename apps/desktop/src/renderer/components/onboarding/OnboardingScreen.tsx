import type { AgentId } from "@kosmos/contracts";
import { type CSSProperties, useEffect, useRef, useState } from "react";
import { useFirstPaint } from "../../lib/first-paint.ts";
import { useAgents } from "../../stores/agents-store.ts";
import { useOnboarding } from "../../stores/onboarding-store.ts";
import { Button } from "../ui/button.tsx";
import { TitleBar } from "../window/TitleBar.tsx";
import { AgentCard } from "./AgentCard.tsx";
import { JobDialog } from "./JobDialog.tsx";

/*
 * The entrance, in reading order: title and subtitle as one beat, then the cards in a wave whose gaps
 * shrink as it goes, then the buttons fading in place. Everything is clickable while it plays.
 */
const CARD_DELAYS = [90, 140, 180, 210, 235, 255];
const BUTTONS_DELAY = 320;

function cardDelay(index: number): number {
  return CARD_DELAYS[index] ?? CARD_DELAYS[CARD_DELAYS.length - 1] ?? 0;
}

function rise(distance: number, delay: number): CSSProperties {
  return { "--rise": `${distance}px`, "--rise-delay": `${delay}ms` } as CSSProperties;
}

export function OnboardingScreen() {
  const agents = useAgents((state) => state.agents);
  const firstRun = useOnboarding((state) => !state.completed);
  const finish = useOnboarding((state) => state.finish);
  const [viewing, setViewing] = useState<AgentId | null>(null);
  const [jobOpen, setJobOpen] = useState(false);
  // First run needs one working agent; afterwards this screen is just a place to manage them.
  const canFinish = !firstRun || agents.some((agent) => agent.readiness === "ready");
  const continueButton = useRef<HTMLButtonElement>(null);
  const painted = useFirstPaint();

  useEffect(() => useAgents.getState().refresh(), []);

  const proceed = () => {
    if (canFinish) return finish();
    continueButton.current?.animate(
      [{ transform: "translateX(0)" }, { transform: "translateX(-4px)" }, { transform: "translateX(4px)" }, { transform: "translateX(0)" }],
      { duration: 240, easing: "cubic-bezier(0.23, 1, 0.32, 1)" },
    );
  };

  return (
    <div className="flex h-screen flex-col">
      <TitleBar />
      <div className="flex min-h-0 flex-1 overflow-y-auto [scrollbar-gutter:stable_both-edges]">
        {/* `my-auto` centers it while it fits and lets it scroll from the top once it doesn't. */}
        <main
          className="mx-auto my-auto flex w-full max-w-5xl flex-col items-center px-8 py-12"
          data-entrance={painted ? "running" : "pending"}
        >
          <h1 className="rise-in text-[26px] font-semibold tracking-tight" style={rise(12, 0)}>{firstRun ? "Set up your agents" : "Agents"}</h1>
          {firstRun && (
            <p className="rise-in mt-2 text-sm text-muted-foreground" style={rise(12, 0)}>
              Kosmos installs, signs in and updates your coding agents. Get one ready to start.
            </p>
          )}
          <ul className="mt-10 grid w-full grid-cols-[repeat(auto-fit,minmax(8.5rem,1fr))] gap-3">
            {agents.map((agent, index) => (
              <AgentCard
                key={agent.id}
                agent={agent}
                enterDelay={cardDelay(index)}
                onOpenJob={() => {
                  setViewing(agent.id);
                  setJobOpen(true);
                }}
              />
            ))}
          </ul>
          <div className="rise-in mt-8 flex gap-2" style={rise(0, BUTTONS_DELAY)}>
            {firstRun && (
              <Button variant="ghost" onClick={finish}>
                Skip for now
              </Button>
            )}
            <Button
              ref={continueButton}
              aria-disabled={!canFinish}
              {...(canFinish ? {} : { title: "Get at least one agent ready first" })}
              onClick={proceed}
            >
              {firstRun ? "Continue" : "Done"}
            </Button>
          </div>
        </main>
      </div>
      <JobDialog
        agent={agents.find((agent) => agent.id === viewing) ?? null}
        open={jobOpen}
        onClose={() => setJobOpen(false)}
      />
    </div>
  );
}
