import { useRef } from "react";
import { rise } from "../../lib/entrance.ts";
import { useFirstPaint } from "../../lib/first-paint.ts";
import { useAgents } from "../../stores/agents-store.ts";
import { useOnboarding } from "../../stores/onboarding-store.ts";
import { AgentShelf } from "../agents/AgentShelf.tsx";
import { JobDialog } from "../agents/JobDialog.tsx";
import { useJobViewer } from "../agents/job-viewer.ts";
import { Button } from "../ui/button.tsx";
import { TitleBar } from "../window/TitleBar.tsx";

/*
 * The entrance, in reading order: title and subtitle as one beat, then the cards in a wave whose gaps
 * shrink as it goes, then the buttons fading in place. Everything is clickable while it plays.
 */
const CARD_DELAYS = [90, 140, 180, 210, 235, 255];
const BUTTONS_DELAY = 320;

function cardDelay(index: number): number {
  return CARD_DELAYS[index] ?? CARD_DELAYS[CARD_DELAYS.length - 1] ?? 0;
}

/** The first run's agent setup. Afterwards agents are managed from settings. */
export function OnboardingScreen() {
  const finish = useOnboarding((state) => state.finish);
  // Getting started needs one working agent.
  const canFinish = useAgents((state) => state.agents.some((agent) => agent.readiness === "ready"));
  const continueButton = useRef<HTMLButtonElement>(null);
  const painted = useFirstPaint();
  const job = useJobViewer();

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
          <h1 className="rise-in text-heading font-semibold tracking-tight" style={rise({ from: 12 })}>
            Set up your agents
          </h1>
          <p className="rise-in mt-2 text-sm text-muted-foreground" style={rise({ from: 12 })}>
            Kosmos installs, signs in and updates your coding agents. Get one ready to start.
          </p>
          <AgentShelf className="mt-10" enterDelay={cardDelay} onOpenJob={job.show} />
          <div className="rise-in mt-8 flex gap-2" style={rise({ from: 0, delay: BUTTONS_DELAY })}>
            <Button variant="ghost" onClick={finish}>
              Skip for now
            </Button>
            <Button
              ref={continueButton}
              aria-disabled={!canFinish}
              {...(canFinish ? {} : { title: "Get at least one agent ready first" })}
              onClick={proceed}
            >
              Continue
            </Button>
          </div>
        </main>
      </div>
      <JobDialog {...job} />
    </div>
  );
}
