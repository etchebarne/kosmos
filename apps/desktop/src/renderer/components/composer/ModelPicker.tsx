import type { AgentChatOptions, AgentId, ModelOption, TurnSelection } from "@kosmos/contracts";
import { Command, CommandEmpty, CommandInput, CommandItem, CommandList } from "@ui-sdk/react/command";
import { Listbox, ListboxItem, ListboxItemIndicator } from "@ui-sdk/react/listbox";
import { Popover, PopoverContent, PopoverTrigger } from "@ui-sdk/react/popover";
import { Check, ChevronDown, Search } from "lucide-react";
import { type ReactNode, useId, useState } from "react";
import { cn } from "@/lib/class-names";
import { useAgents } from "../../stores/agents-store.ts";
import { useSettings } from "../../stores/settings-store.ts";
import { AgentLogo } from "../agents/AgentLogo.tsx";
import { buttonVariants } from "../ui/button.tsx";
import { POPUP_MOTION } from "../ui/popup-motion.ts";
import { Tabs, TabsList, TabsPanel, TabsTab } from "../ui/tabs.tsx";
import { Tooltip, TooltipContent, TooltipTrigger } from "../ui/tooltip.tsx";

/** Opening the picker goes straight to the search, so typing narrows the models. */
const SEARCH = '[data-slot="command-input"]';

interface ModelPickerProps {
  readonly agentId: AgentId;
  /** Offered while the thread doesn't exist yet; afterwards its agent is set. */
  readonly canChangeAgent: boolean;
  readonly options: AgentChatOptions | undefined;
  readonly model: ModelOption | null;
  readonly effort: TurnSelection["effort"];
}

/** The agent, its model and how hard the model thinks, chosen side by side in one popover. */
export function ModelPicker({ agentId, canChangeAgent, options, model, effort }: ModelPickerProps) {
  const [open, setOpen] = useState(false);
  const agentName = useAgents((state) => state.agents.find((candidate) => candidate.id === agentId)?.name);
  const effortName = model?.efforts.find((candidate) => candidate.id === effort)?.name;
  const close = () => setOpen(false);
  const columns = (
    <>
      <ModelColumn agentId={agentId} options={options} model={model} onPicked={model?.efforts.length ? undefined : close} />
      {model && model.efforts.length > 0 && <EffortColumn agentId={agentId} model={model} effort={effort} onPicked={close} />}
    </>
  );
  return (
    <Popover open={open} onOpenChange={setOpen}>
      <PopoverTrigger aria-label="Model" className={cn(buttonVariants({ variant: "ghost", size: "sm" }), "min-w-0 shrink px-2 text-muted-foreground")}>
        <AgentLogo agentId={agentId} size={14} />
        <span className="truncate">{model?.name ?? agentName ?? agentId}</span>
        {effortName && <span className="shrink-0 text-faint-foreground">{effortName}</span>}
        <ChevronDown className="size-3 shrink-0 opacity-60" />
      </PopoverTrigger>
      <PopoverContent aria-label="Model" initialFocus={SEARCH} side="top" align="start" sideOffset={6} className={cn("m-0 flex max-w-(--available-width) overflow-hidden rounded-xl p-0 text-popover-foreground depth-overlay outline-none", POPUP_MOTION)}>
        {canChangeAgent ? <AgentRail agentId={agentId}>{columns}</AgentRail> : columns}
      </PopoverContent>
    </Popover>
  );
}

/** Agents as a rail of logos, whose models fill the panel beside it. */
function AgentRail({ agentId, children }: { readonly agentId: AgentId; readonly children: ReactNode }) {
  const agents = useAgents((state) => state.agents);
  const update = useSettings((state) => state.update);
  return (
    <Tabs value={agentId} onValueChange={(value) => update({ chat: { agent: value as AgentId } })} orientation="vertical" className="gap-0">
      <TabsList aria-label="Agent" className="gap-1 border-r p-1.5">
        {agents.map((agent) => (
          <Tooltip key={agent.id}>
            <TooltipTrigger
              render={
                // Disabled agents still answer the pointer, so their tooltip can say why.
                <TabsTab value={agent.id} disabled={agent.readiness !== "ready"} aria-label={agent.name} className="size-8 justify-center p-0 data-disabled:pointer-events-auto" />
              }
            >
              <AgentLogo agentId={agent.id} size={16} />
            </TooltipTrigger>
            <TooltipContent side="left">{agent.readiness === "ready" ? agent.name : `${agent.name} isn't ready`}</TooltipContent>
          </Tooltip>
        ))}
      </TabsList>
      <TabsPanel value={agentId} className="flex">
        {children}
      </TabsPanel>
    </Tabs>
  );
}

interface ModelColumnProps {
  readonly agentId: AgentId;
  readonly options: AgentChatOptions | undefined;
  readonly model: ModelOption | null;
  /** Absent when picking a model leaves something else to choose. */
  readonly onPicked: (() => void) | undefined;
}

function ModelColumn({ agentId, options, model, onPicked }: ModelColumnProps) {
  const models = useSettings((state) => state.settings?.chat.models);
  const update = useSettings((state) => state.update);
  const pick = (id: string) => {
    update({ chat: { models: { ...models, [agentId]: id } } });
    onPicked?.();
  };
  return (
    // Keyed by agent so a switch starts on its chosen model with an empty search.
    <Command key={agentId} defaultValue={model?.id ?? null} onAction={pick} className="flex h-80 max-h-(--available-height) w-64 flex-col">
      <div className="flex items-center gap-2 border-b px-3">
        <Search className="size-4 shrink-0 text-muted-foreground" />
        <CommandInput placeholder="Search models" aria-label="Search models" className="h-10 min-w-0 flex-1 bg-transparent text-sm outline-none placeholder:text-muted-foreground" />
      </div>
      <CommandEmpty className="px-3 py-6 not-data-empty:hidden text-center text-xs text-faint-foreground">{emptyMessage(options)}</CommandEmpty>
      <CommandList aria-label="Models" className="min-h-0 flex-1 overflow-y-auto p-1.5 empty:hidden">
        {options?.models.map((candidate) => (
          <CommandItem key={candidate.id} value={candidate.id} label={candidate.name} className="flex h-8 cursor-default items-center gap-2 rounded-md px-2 text-sm select-none data-highlighted:bg-accent data-highlighted:text-accent-foreground">
            <AgentLogo agentId={agentId} size={14} />
            <span className="min-w-0 flex-1 truncate">{candidate.name}</span>
            {candidate.id === model?.id && <Check className="size-4 shrink-0" />}
          </CommandItem>
        ))}
      </CommandList>
    </Command>
  );
}

function emptyMessage(options: AgentChatOptions | undefined): string {
  if (!options) return "Asking for models…";
  return options.models.length > 0 ? "No models found" : "Runs the agent's own default model";
}

const DEFAULT_EFFORT = "";

interface EffortColumnProps {
  readonly agentId: AgentId;
  readonly model: ModelOption;
  readonly effort: TurnSelection["effort"];
  onPicked(): void;
}

function EffortColumn({ agentId, model, effort, onPicked }: EffortColumnProps) {
  const efforts = useSettings((state) => state.settings?.chat.efforts);
  const update = useSettings((state) => state.update);
  const heading = useId();
  const pick = (value: string | null) => {
    const { [agentId]: _cleared, ...others } = efforts ?? {};
    // The whole map is replaced, so leaving this agent out is how its effort goes back to default.
    update({ chat: { efforts: value === null || value === DEFAULT_EFFORT ? others : { ...others, [agentId]: value } } });
    onPicked();
  };
  return (
    <div className="flex w-44 flex-col border-l">
      <div className="flex h-10 items-center border-b px-3">
        <span id={heading} className="text-sm text-muted-foreground">
          Reasoning
        </span>
      </div>
      <Listbox aria-labelledby={heading} activation="manual" value={effort ?? DEFAULT_EFFORT} onValueChange={pick} className="flex min-h-0 flex-1 flex-col overflow-y-auto p-1.5 outline-none">
        {[{ id: DEFAULT_EFFORT, name: "Default" }, ...model.efforts].map((candidate) => (
          <ListboxItem key={candidate.id} value={candidate.id} className="flex h-8 cursor-default items-center gap-2 rounded-md px-2 text-sm select-none hover:bg-accent hover:text-accent-foreground data-highlighted:bg-accent data-highlighted:text-accent-foreground">
            <span className="min-w-0 flex-1 truncate">{candidate.name}</span>
            <ListboxItemIndicator className="flex">
              <Check className="size-4" />
            </ListboxItemIndicator>
          </ListboxItem>
        ))}
      </Listbox>
    </div>
  );
}
