import type { AccessMode } from "@kosmos/contracts";
import { ChevronDown, ShieldCheck } from "lucide-react";
import type { ReactNode } from "react";
import { useSettings } from "../../stores/settings-store.ts";
import { cn } from "@/lib/class-names";
import { buttonVariants } from "../ui/button.tsx";
import { Menu, MenuContent, MenuRadioGroup, MenuRadioItem, MenuTrigger } from "../ui/menu.tsx";
import { ACCESS_MODES } from "./composer-selection.ts";

/** A quiet control in the composer's footer that opens a menu. */
export function ComposerMenu({ label, trigger, children, disabled = false }: { readonly label: string; readonly trigger: ReactNode; readonly children: ReactNode; readonly disabled?: boolean }) {
  return (
    <Menu>
      <MenuTrigger aria-label={label} disabled={disabled} className={cn(buttonVariants({ variant: "ghost", size: "sm" }), "min-w-0 shrink px-2 text-muted-foreground")}>
        {trigger}
        <ChevronDown className="size-3 shrink-0 opacity-60" />
      </MenuTrigger>
      <MenuContent side="top" className="w-auto max-w-80 min-w-48">
        {children}
      </MenuContent>
    </Menu>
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
      <MenuRadioGroup value={access} onValueChange={(value) => update({ chat: { access: value as AccessMode } })}>
        {offered.map((mode) => (
          <MenuRadioItem key={mode} value={mode} className="items-start">
            <span className="flex flex-col">
              {ACCESS_MODES[mode].label}
              <span className="text-xs text-muted-foreground">{ACCESS_MODES[mode].detail}</span>
            </span>
          </MenuRadioItem>
        ))}
      </MenuRadioGroup>
    </ComposerMenu>
  );
}
