import {
  Menu,
  MenuContent as MenuContentPart,
  MenuGroup,
  MenuGroupLabel as MenuGroupLabelPart,
  MenuItem as MenuItemPart,
  MenuItemIndicator,
  MenuRadioGroup,
  MenuRadioItem as MenuRadioItemPart,
  MenuSeparator as MenuSeparatorPart,
  MenuTrigger,
} from "@ui-sdk/react/menu";
import { CheckIcon } from "lucide-react";
import { cn } from "@/lib/class-names";
import type { StyledPartProps } from "./part-props.ts";
import { POPUP_MOTION } from "./popup-motion.ts";

const ITEM =
  "relative flex cursor-default items-center gap-1.5 rounded-md px-1.5 py-1 text-sm outline-hidden select-none data-highlighted:bg-accent data-highlighted:text-accent-foreground data-disabled:pointer-events-none data-disabled:opacity-50 [&_svg]:pointer-events-none [&_svg]:shrink-0 [&_svg:not([class*='size-'])]:size-4";

function MenuContent({ className, sideOffset = 4, align = "start", ...props }: StyledPartProps<typeof MenuContentPart>) {
  return (
    <MenuContentPart
      sideOffset={sideOffset}
      align={align}
      className={cn("m-0 max-h-(--available-height) min-w-32 overflow-x-hidden overflow-y-auto rounded-lg p-1 text-popover-foreground depth-overlay outline-none", POPUP_MOTION, className)}
      {...props}
    />
  );
}

function MenuGroupLabel({ className, ...props }: StyledPartProps<typeof MenuGroupLabelPart>) {
  return <MenuGroupLabelPart className={cn("px-1.5 py-1 text-xs font-medium text-muted-foreground", className)} {...props} />;
}

function MenuItem({ className, ...props }: StyledPartProps<typeof MenuItemPart>) {
  return <MenuItemPart className={cn(ITEM, "data-destructive:text-destructive data-destructive:data-highlighted:bg-destructive/10 data-destructive:data-highlighted:text-destructive", className)} {...props} />;
}

function MenuRadioItem({ className, children, ...props }: StyledPartProps<typeof MenuRadioItemPart>) {
  return (
    <MenuRadioItemPart className={cn(ITEM, "pr-8", className)} {...props}>
      {children}
      <MenuItemIndicator className="pointer-events-none absolute right-2 flex items-center justify-center">
        <CheckIcon />
      </MenuItemIndicator>
    </MenuRadioItemPart>
  );
}

function MenuSeparator({ className, ...props }: StyledPartProps<typeof MenuSeparatorPart>) {
  return <MenuSeparatorPart className={cn("-mx-1 my-1 h-px bg-border", className)} {...props} />;
}

export { Menu, MenuContent, MenuGroup, MenuGroupLabel, MenuItem, MenuRadioGroup, MenuRadioItem, MenuSeparator, MenuTrigger };
