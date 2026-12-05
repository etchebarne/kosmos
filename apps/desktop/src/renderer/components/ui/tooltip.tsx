import { Tooltip, TooltipArrow, TooltipContent as TooltipContentPart, TooltipTrigger } from "@ui-sdk/react/tooltip";
import { cn } from "@/lib/class-names";
import type { StyledPartProps } from "./part-props.ts";
import { POPUP_MOTION } from "./popup-motion.ts";

function TooltipContent({ className, children, sideOffset = 6, ...props }: StyledPartProps<typeof TooltipContentPart>) {
  return (
    <TooltipContentPart
      sideOffset={sideOffset}
      className={cn(
        "m-0 inline-flex w-fit max-w-xs items-center gap-1.5 rounded-md bg-foreground px-3 py-1.5 text-xs text-background data-instant:transition-none",
        POPUP_MOTION,
        className,
      )}
      {...props}
    >
      {children}
      <TooltipArrow className="absolute size-2.5 rotate-45 rounded-xs bg-foreground data-[side=bottom]:-top-1 data-[side=left]:-right-1 data-[side=right]:-left-1 data-[side=top]:-bottom-1" />
    </TooltipContentPart>
  );
}

export { Tooltip, TooltipContent, TooltipTrigger };
