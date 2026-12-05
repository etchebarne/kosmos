import type { SlashCommand } from "@kosmos/contracts";
import { TriggerMenu, TriggerMenuContent, TriggerMenuEmpty, TriggerMenuItem, TriggerMenuList, type TriggerDefinition } from "@ui-sdk/react/trigger-menu";
import { type KeyboardEvent, type ReactNode, type RefObject, useState } from "react";
import { cn } from "@/lib/class-names";
import { POPUP_MOTION } from "../ui/popup-motion.ts";
import { matchCommands } from "./slash-commands.ts";

/**
 * A command opens the message, and a path, which has a second slash, isn't one. The list is ranked
 * by `matchCommands`, so the menu doesn't filter it again.
 */
const SLASH: TriggerDefinition = { char: "/", boundary: "start", pattern: /[^\s/\\]/, filter: false };

export interface SlashMenuState {
  readonly open: boolean;
  readonly query: string;
  onOpenChange(open: boolean): void;
  onQueryChange(query: string): void;
}

export function useSlashMenu(): SlashMenuState {
  const [open, setOpen] = useState(false);
  const [query, setQuery] = useState("");
  return { open, query, onOpenChange: setOpen, onQueryChange: setQuery };
}

/**
 * True when the key is the menu's: moving through it, choosing, or closing it. A command typed out
 * in full is ready to send, so Enter on one is left to the composer instead of being taken twice.
 */
export function slashMenuTakes(menu: SlashMenuState, commands: readonly SlashCommand[], event: KeyboardEvent): boolean {
  if (!menu.open || event.nativeEvent.isComposing) return false;
  return !(event.key === "Enter" && commands.some((command) => command.name === menu.query));
}

interface SlashMenuProps {
  readonly menu: SlashMenuState;
  readonly commands: readonly SlashCommand[];
  /** The composer, which the list floats above at its full width. */
  readonly anchor: RefObject<HTMLElement | null>;
  /** Holds the message field, a `TriggerMenuInput`. */
  readonly children: ReactNode;
}

/** The commands that come up while one is typed at the start of a message. */
export function SlashMenu({ menu, commands, anchor, children }: SlashMenuProps) {
  return (
    <TriggerMenu triggers={commands.length > 0 ? [SLASH] : []} onOpenChange={menu.onOpenChange} onQueryChange={menu.onQueryChange}>
      {children}
      <TriggerMenuContent
        side="top"
        align="start"
        sideOffset={8}
        anchor={{ getBoundingClientRect: () => anchor.current?.getBoundingClientRect() ?? new DOMRect() }}
        className={cn("m-0 max-h-72 w-(--anchor-width) overflow-y-auto rounded-lg p-1 text-popover-foreground depth-overlay", POPUP_MOTION)}
      >
        <TriggerMenuEmpty className="px-2 py-1.5 text-sm text-muted-foreground select-none">No matching command</TriggerMenuEmpty>
        <TriggerMenuList aria-label="Commands">
          {matchCommands(commands, menu.query).map((command) => (
            <CommandRow key={command.name} command={command} />
          ))}
        </TriggerMenuList>
      </TriggerMenuContent>
    </TriggerMenu>
  );
}

function CommandRow({ command }: { readonly command: SlashCommand }) {
  return (
    <TriggerMenuItem
      value={command.name}
      label={command.name}
      className="flex w-full cursor-default items-baseline gap-2 rounded-md px-2 py-1.5 text-left text-sm outline-none select-none data-highlighted:bg-accent data-highlighted:text-accent-foreground"
    >
      <span className="shrink-0 font-medium">/{command.name}</span>
      {command.argumentHint && <span className="max-w-40 shrink-0 truncate text-xs text-faint-foreground">{command.argumentHint}</span>}
      <span title={command.description} className="min-w-0 flex-1 truncate text-muted-foreground">
        {command.description}
      </span>
    </TriggerMenuItem>
  );
}
