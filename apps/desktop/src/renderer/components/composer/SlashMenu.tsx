import type { SlashCommand } from "@kosmos/contracts";
import { type KeyboardEvent, type RefObject, useEffect, useRef, useState } from "react";
import { cn } from "@/lib/class-names";
import { commandWordEnd, matchCommands, slashQuery } from "./slash-commands.ts";

interface SlashMenuOptions {
  readonly input: RefObject<HTMLTextAreaElement | null>;
  readonly commands: readonly SlashCommand[];
  readonly text: string;
  setText(text: string): void;
}

export interface SlashMenuState {
  readonly open: boolean;
  readonly matches: readonly SlashCommand[];
  readonly highlighted: number;
  /** The text was edited, or only the caret moved: an edit can open the menu, a move can only close it. */
  track(edited: boolean): void;
  /** True when the key was the menu's to take. */
  onKeyDown(event: KeyboardEvent<HTMLTextAreaElement>): boolean;
  highlight(index: number): void;
  choose(command: SlashCommand): void;
}

/** The list of commands that comes up while one is being typed at the start of a message. */
export function useSlashMenu({ input, commands, text, setText }: SlashMenuOptions): SlashMenuState {
  const [query, setQuery] = useState<string | null>(null);
  const [highlighted, setHighlighted] = useState(0);
  /** Escape closed it, and it stays closed until this command is typed away. */
  const dismissed = useRef(false);
  // The text can change from outside: a message sent, a draft restored.
  useEffect(() => {
    if (!text.startsWith("/")) setQuery(null);
  }, [text]);

  const matches = query === null ? [] : matchCommands(commands, query);
  const open = query !== null && commands.length > 0;

  const close = () => setQuery(null);

  const track = (edited: boolean) => {
    const typed = input.current ? slashQuery(input.current.value, input.current.selectionStart) : null;
    if (typed === null) dismissed.current = false;
    if (typed === null || dismissed.current || (!edited && query === null)) return close();
    if (typed !== query) setHighlighted(0);
    setQuery(typed);
  };

  const choose = (command: SlashCommand) => {
    const field = input.current;
    if (!field) return;
    field.setRangeText(`/${command.name} `, 0, commandWordEnd(field.value), "end");
    setText(field.value);
    close();
  };

  const move = (by: number) => setHighlighted((highlighted + by + matches.length) % matches.length);

  const onKeyDown = (event: KeyboardEvent<HTMLTextAreaElement>): boolean => {
    if (!open || event.nativeEvent.isComposing) return false;
    if (event.key === "Escape") return (dismissed.current = true), close(), consume(event);
    const chosen = matches[highlighted];
    if (!chosen || event.shiftKey || event.ctrlKey || event.metaKey || event.altKey) return false;
    if (event.key === "ArrowDown") return move(1), consume(event);
    if (event.key === "ArrowUp") return move(-1), consume(event);
    // A command typed out in full is ready to send; Enter shouldn't have to be pressed twice for it.
    if (event.key === "Tab" || (event.key === "Enter" && chosen.name !== query)) return choose(chosen), consume(event);
    return false;
  };

  return { open, matches, highlighted, track, onKeyDown, highlight: setHighlighted, choose };
}

function consume(event: KeyboardEvent): true {
  event.preventDefault();
  return true;
}

/** Floats over the conversation, just above the composer it belongs to. */
export function SlashMenu({ menu }: { readonly menu: SlashMenuState }) {
  if (!menu.open) return null;
  return (
    <div role="listbox" aria-label="Commands" className="absolute inset-x-0 bottom-full z-50 mb-2 max-h-72 overflow-y-auto rounded-lg p-1 text-popover-foreground depth-overlay">
      {menu.matches.length === 0 && <p className="px-2 py-1.5 text-sm text-muted-foreground select-none">No matching command</p>}
      {menu.matches.map((command, index) => (
        <CommandRow key={command.name} command={command} active={index === menu.highlighted} onPoint={() => menu.highlight(index)} onChoose={() => menu.choose(command)} />
      ))}
    </div>
  );
}

interface CommandRowProps {
  readonly command: SlashCommand;
  readonly active: boolean;
  onPoint(): void;
  onChoose(): void;
}

function CommandRow({ command, active, onPoint, onChoose }: CommandRowProps) {
  const row = useRef<HTMLButtonElement>(null);
  useEffect(() => {
    if (active) row.current?.scrollIntoView({ block: "nearest" });
  }, [active]);
  return (
    <button
      ref={row}
      type="button"
      role="option"
      aria-selected={active}
      tabIndex={-1}
      // Keeps the caret in the message while a command is picked with the mouse.
      onMouseDown={(event) => event.preventDefault()}
      onMouseMove={() => !active && onPoint()}
      onClick={onChoose}
      className={cn("flex w-full cursor-default items-baseline gap-2 rounded-md px-2 py-1.5 text-left text-sm outline-none select-none", active && "bg-accent text-accent-foreground")}
    >
      <span className="shrink-0 font-medium">/{command.name}</span>
      {command.argumentHint && <span className="max-w-40 shrink-0 truncate text-xs text-faint-foreground">{command.argumentHint}</span>}
      <span title={command.description} className="min-w-0 flex-1 truncate text-muted-foreground">
        {command.description}
      </span>
    </button>
  );
}
