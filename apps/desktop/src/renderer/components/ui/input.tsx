import { Input as InputPart } from "@ui-sdk/react/input";
import { cn } from "@/lib/class-names";
import type { StyledPartProps } from "./part-props.ts";

/** A sunken text field; shared with fields other parts render, like a color picker's hex code. */
const inputClass =
  "h-8 w-full min-w-0 rounded-lg border depth-well px-2.5 py-1 text-base transition-colors outline-none placeholder:text-muted-foreground focus-visible:border-ring focus-visible:ring-3 focus-visible:ring-ring/50 data-disabled:pointer-events-none data-disabled:cursor-not-allowed data-disabled:opacity-50 aria-invalid:border-destructive aria-invalid:ring-3 aria-invalid:ring-destructive/20 md:text-sm dark:aria-invalid:border-destructive/50 dark:aria-invalid:ring-destructive/40";

function Input({ className, ...props }: StyledPartProps<typeof InputPart>) {
  return <InputPart className={cn(inputClass, className)} {...props} />;
}

export { Input, inputClass };
