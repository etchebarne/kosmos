import type { ForecastedWindow, ProviderUsage } from "@kosmos/contracts";
import { Menu as MenuPrimitive } from "@base-ui/react/menu";
import { useAgentName } from "../../stores/agents-store.ts";
import { AgentLogo } from "../agents/AgentLogo.tsx";
import { PacePill } from "./PacePill.tsx";
import { pickWindow, useUsagePicks } from "./usage-picks.ts";
import { TONE_COLOR, UsageBar } from "./UsageMeter.tsx";
import { formatPlan, formatResetDuration, shownWindow, usageTone, windowTitle, wholePercent } from "./usage-presentation.ts";

/**
 * The featured agent: one window at a time, big. Every part has a fixed height, so switching agents
 * or windows never moves anything.
 */
export function UsageSpotlight({ usage, now }: { readonly usage: ProviderUsage; readonly now: number }) {
  const name = useAgentName(usage.provider);
  const plan = formatPlan(usage.plan, usage.provider);
  const { pickedWindows } = useUsagePicks();
  const window = shownWindow(usage, pickedWindows[usage.provider]);
  if (!window) return null;
  const glow = `color-mix(in oklab, ${TONE_COLOR[usageTone(window.usedPercent)]} 14%, transparent)`;
  return (
    <div className="relative mx-2.5 mb-1.5 overflow-hidden rounded-lg px-3.5 py-3 depth-surface">
      <div aria-hidden className="pointer-events-none absolute inset-0" style={{ background: `radial-gradient(120% 90% at 0% 0%, ${glow}, transparent 60%)` }} />
      <div className="relative flex h-5 items-center justify-between gap-2">
        <span className="flex min-w-0 items-center gap-1.5 text-[13px] font-medium whitespace-nowrap">
          <AgentLogo agentId={usage.provider} size={16} />
          {name}
          {plan && <span className="font-normal text-muted-foreground">{plan}</span>}
        </span>
        <PacePill window={window} now={now} />
      </div>
      <div className="relative mt-2 mb-2.5 flex h-14 items-end justify-between">
        <span className="flex items-baseline">
          <span className="text-[52px] leading-[0.86] font-semibold tracking-[-0.03em] tabular-nums">
            {wholePercent(window.usedPercent)}
            <span className="ml-0.5 text-[0.42em] font-medium tracking-normal opacity-55">%</span>
          </span>
          <span className="ml-2 text-xs text-muted-foreground">used</span>
        </span>
        <span className="flex flex-col items-end gap-2">
          <WindowPicker usage={usage} shown={window} />
          {window.resetsAt !== null && (
            <span className="text-[11px] whitespace-nowrap text-muted-foreground">
              resets in
              <strong className="ml-1 text-[15px] font-medium text-foreground tabular-nums">{formatResetDuration(window.resetsAt - now)}</strong>
            </span>
          )}
        </span>
      </div>
      <UsageBar window={window} size="large" label={`${name} ${windowTitle(window.windowMinutes)} usage`} className="relative" />
    </div>
  );
}

/** With several windows, a switch that sets the one this agent is shown by everywhere; with one, its name. */
function WindowPicker({ usage, shown }: { readonly usage: ProviderUsage; readonly shown: ForecastedWindow }) {
  if (usage.windows.length < 2) {
    return <span className="flex h-[22px] items-center text-[11px] text-muted-foreground">{windowTitle(shown.windowMinutes)} limit</span>;
  }
  return (
    <MenuPrimitive.RadioGroup
      aria-label="Limit shown"
      value={shown.windowMinutes}
      onValueChange={(minutes: number) => pickWindow(usage.provider, minutes)}
      className="flex h-[22px] rounded-md p-0.5 depth-well"
    >
      {usage.windows.map((window) => (
        <MenuPrimitive.RadioItem
          key={window.windowMinutes}
          value={window.windowMinutes}
          closeOnClick={false}
          className="flex h-[18px] cursor-pointer items-center rounded-[5px] px-2 text-[11px] text-muted-foreground outline-none transition-colors duration-150 hover:text-foreground focus-visible:ring-1 focus-visible:ring-ring data-checked:text-foreground data-checked:depth-control"
        >
          {windowTitle(window.windowMinutes)}
        </MenuPrimitive.RadioItem>
      ))}
    </MenuPrimitive.RadioGroup>
  );
}
