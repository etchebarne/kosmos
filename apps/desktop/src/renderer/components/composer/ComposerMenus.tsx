import type { AccessMode, AgentChatOptions, AgentId, ModelOption, TurnSelection } from "@kosmos/contracts";
import { ChevronDown, ShieldCheck } from "lucide-react";
import type { ReactNode } from "react";
import { useAgents } from "../../stores/agents-store.ts";
import { useSettings } from "../../stores/settings-store.ts";
import { AgentLogo } from "../agents/AgentLogo.tsx";
import { Button } from "../ui/button.tsx";
import { DropdownMenu, DropdownMenuContent, DropdownMenuGroup, DropdownMenuLabel, DropdownMenuRadioGroup, DropdownMenuRadioItem, DropdownMenuSeparator, DropdownMenuTrigger } from "../ui/dropdown-menu.tsx";
import { ACCESS_MODES } from "./composer-selection.ts";

/** A quiet control in the composer's footer that opens a menu. */
export function ComposerMenu({ label, trigger, children, disabled }: { readonly label: string; readonly trigger: ReactNode; readonly children: ReactNode; readonly disabled?: boolean }) {
  return (
    <DropdownMenu>
      <DropdownMenuTrigger render={<Button type="button" variant="ghost" size="sm" aria-label={label} title={label} disabled={disabled} className="min-w-0 shrink px-2 text-muted-foreground" />}>
        {trigger}
        <ChevronDown className="size-3 shrink-0 opacity-60" />
      </DropdownMenuTrigger>
      <DropdownMenuContent side="top" className="w-auto max-w-80 min-w-48">
        {children}
      </DropdownMenuContent>
    </DropdownMenu>
  );
}

interface ModelMenuProps {
  readonly agentId: AgentId;
  /** Offered while the thread doesn't exist yet; afterwards its agent is set. */
  readonly canChangeAgent: boolean;
  readonly options: AgentChatOptions | undefined;
  readonly model: ModelOption | null;
}

/** The agent and its model. */
export function ModelMenu({ agentId, canChangeAgent, options, model }: ModelMenuProps) {
  const agents = useAgents((state) => state.agents);
  const chat = useSettings((state) => state.settings?.chat);
  const update = useSettings((state) => state.update);
  const agent = agents.find((candidate) => candidate.id === agentId);
  if (!chat) return null;
  return (
    <ComposerMenu
      label="Agent and model"
      trigger={
        <>
          <AgentLogo agentId={agentId} size={14} />
          <span className="truncate">{model?.name ?? agent?.name ?? agentId}</span>
        </>
      }
    >
      {canChangeAgent && (
        <>
          <DropdownMenuRadioGroup value={agentId} onValueChange={(value) => update({ chat: { agent: value as AgentId } })}>
            {agents.map((candidate) => (
              <DropdownMenuRadioItem key={candidate.id} value={candidate.id} disabled={candidate.readiness !== "ready"} closeOnClick={false}>
                <AgentLogo agentId={candidate.id} size={14} />
                {candidate.name}
              </DropdownMenuRadioItem>
            ))}
          </DropdownMenuRadioGroup>
          <DropdownMenuSeparator />
        </>
      )}
      <DropdownMenuGroup>
        <DropdownMenuLabel>{options ? (options.models.length > 0 ? "Model" : "The agent's own default model") : "Asking for models…"}</DropdownMenuLabel>
        <DropdownMenuRadioGroup value={model?.id ?? ""} onValueChange={(value) => update({ chat: { models: { ...chat.models, [agentId]: value as string } } })}>
          {options?.models.map((candidate) => (
            <DropdownMenuRadioItem key={candidate.id} value={candidate.id} title={candidate.description ?? undefined}>
              {candidate.name}
            </DropdownMenuRadioItem>
          ))}
        </DropdownMenuRadioGroup>
      </DropdownMenuGroup>
    </ComposerMenu>
  );
}

const DEFAULT_EFFORT = "";

/** How hard the model thinks; absent for a model whose reasoning can't be set. */
export function EffortMenu({ agentId, model, effort }: { readonly agentId: AgentId; readonly model: ModelOption | null; readonly effort: TurnSelection["effort"] }) {
  const chat = useSettings((state) => state.settings?.chat);
  const update = useSettings((state) => state.update);
  if (!chat || !model || model.efforts.length === 0) return null;
  const choose = (value: string) => {
    const { [agentId]: _cleared, ...others } = chat.efforts;
    // The whole map is replaced, so leaving this agent out is how its effort goes back to default.
    update({ chat: { efforts: value === DEFAULT_EFFORT ? others : { ...others, [agentId]: value } } });
  };
  return (
    <ComposerMenu label="Reasoning effort" trigger={<span className="truncate">{model.efforts.find((candidate) => candidate.id === effort)?.name ?? "Default"}</span>}>
      <DropdownMenuGroup>
        <DropdownMenuLabel>Reasoning</DropdownMenuLabel>
        <DropdownMenuRadioGroup value={effort ?? DEFAULT_EFFORT} onValueChange={(value) => choose(value as string)}>
          <DropdownMenuRadioItem value={DEFAULT_EFFORT}>Default</DropdownMenuRadioItem>
          {model.efforts.map((candidate) => (
            <DropdownMenuRadioItem key={candidate.id} value={candidate.id}>
              {candidate.name}
            </DropdownMenuRadioItem>
          ))}
        </DropdownMenuRadioGroup>
      </DropdownMenuGroup>
    </ComposerMenu>
  );
}

/** How much the agent may do without asking. */
export function AccessMenu({ access, offered }: { readonly access: AccessMode; readonly offered: readonly AccessMode[] }) {
  const update = useSettings((state) => state.update);
  return (
    <ComposerMenu
      label="Access"
      trigger={
        <>
          <ShieldCheck className="size-3.5" />
          <span className="truncate">{ACCESS_MODES[access].label}</span>
        </>
      }
    >
      <DropdownMenuRadioGroup value={access} onValueChange={(value) => update({ chat: { access: value as AccessMode } })}>
        {offered.map((mode) => (
          <DropdownMenuRadioItem key={mode} value={mode} className="items-start">
            <span className="flex flex-col">
              {ACCESS_MODES[mode].label}
              <span className="text-xs text-muted-foreground">{ACCESS_MODES[mode].detail}</span>
            </span>
          </DropdownMenuRadioItem>
        ))}
      </DropdownMenuRadioGroup>
    </ComposerMenu>
  );
}
