import { AUTO_COMPACT_MAX_TOKENS, AUTO_COMPACT_MIN_TOKENS, type FollowUp, type IdleCompaction } from "@kosmos/contracts";
import { NumberInput, NumberInputControl, NumberInputGroup } from "@ui-sdk/react/number-input";
import { useSettings } from "../../stores/settings-store.ts";
import { inputClass } from "../ui/input.tsx";
import { SegmentedChoice, SegmentedChoices } from "./ChoiceGroup.tsx";
import { Field } from "./Field.tsx";

const FOLLOW_UPS: readonly { readonly id: FollowUp; readonly label: string }[] = [
  { id: "steer", label: "Steer" },
  { id: "queue", label: "Queue" },
];

const IDLE_COMPACTIONS: readonly { readonly id: IdleCompaction; readonly label: string }[] = [
  { id: "onReturn", label: "When I return" },
  { id: "beforeCacheExpires", label: "Before the cache expires" },
  { id: "off", label: "Never" },
];

export function ChatSettings() {
  const chat = useSettings((state) => state.settings?.chat);
  const update = useSettings((state) => state.update);
  if (!chat) return null;
  const { followUp, idleCompaction, autoCompactAt } = chat;
  return (
    <div className="flex flex-col gap-9">
      <Field label="Follow-up messages">
        <SegmentedChoices label="Follow-up messages" value={followUp} onChange={(next) => update({ chat: { followUp: next } })}>
          {FOLLOW_UPS.map(({ id, label }) => (
            <SegmentedChoice key={id} value={id}>
              {label}
            </SegmentedChoice>
          ))}
        </SegmentedChoices>
        <p className="max-w-prose text-sm text-muted-foreground">
          What Enter does while the agent is working: steer sends the message into the running turn, queue holds it until the turn ends. Ctrl+Enter does the other for one message.
        </p>
      </Field>
      <Field label="Compact idle threads">
        <SegmentedChoices label="Compact idle threads" value={idleCompaction} onChange={(next) => update({ chat: { idleCompaction: next } })}>
          {IDLE_COMPACTIONS.map(({ id, label }) => (
            <SegmentedChoice key={id} value={id}>
              {label}
            </SegmentedChoice>
          ))}
        </SegmentedChoices>
        <p className="max-w-prose text-sm text-muted-foreground">
          A Claude Code thread over 200,000 tokens costs its whole context again once its prompt cache expires. Kosmos can offer to compact it when you come back to it, or compact it by itself just before the cache runs out.
        </p>
      </Field>
      <Field label="Auto-compact after">
        <AutoCompactInput value={autoCompactAt} onChange={(next) => update({ chat: { autoCompactAt: next } })} />
        <p className="max-w-prose text-sm text-muted-foreground">
          The context size, in tokens, at which Claude Code compacts on its own: {AUTO_COMPACT_MIN_TOKENS.toLocaleString()} to {AUTO_COMPACT_MAX_TOKENS.toLocaleString()}. Leave it empty for Claude's default. Applies to sessions started from now on.
        </p>
      </Field>
    </div>
  );
}

/** A token count, taken when the field is left; one out of range is pulled back into it. Empty is Claude's default. */
function AutoCompactInput({ value, onChange }: { readonly value: number | null; onChange(value: number | null): void }) {
  return (
    <NumberInput
      aria-label="Auto-compact after, in tokens"
      value={value}
      min={AUTO_COMPACT_MIN_TOKENS}
      max={AUTO_COMPACT_MAX_TOKENS}
      step={1}
      onValueCommit={(tokens) => tokens !== value && onChange(tokens)}
    >
      <NumberInputGroup className="max-w-48">
        <NumberInputControl placeholder="Claude's default" className={inputClass} />
      </NumberInputGroup>
    </NumberInput>
  );
}
