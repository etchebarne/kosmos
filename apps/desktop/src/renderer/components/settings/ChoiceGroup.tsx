import { Radio } from "@base-ui/react/radio";
import { RadioGroup } from "@base-ui/react/radio-group";
import type { ReactNode } from "react";
import { cn } from "@/lib/class-names";

interface ChoiceGroupProps<Value extends string> {
  readonly label: string;
  readonly value: Value;
  onChange(value: Value): void;
  readonly className?: string;
  readonly children: ReactNode;
}

/** One of several options, picked by clicking or with the arrow keys. Options are `Choice`s. */
export function ChoiceGroup<Value extends string>({ label, value, onChange, className, children }: ChoiceGroupProps<Value>) {
  return (
    <RadioGroup aria-label={label} value={value} onValueChange={(next) => onChange(next as Value)} className={className}>
      {children}
    </RadioGroup>
  );
}

interface ChoiceProps {
  readonly value: string;
  /** For options shown only as a picture, such as a color. */
  readonly label?: string;
  readonly className?: string;
  readonly children?: ReactNode;
}

/** Checked state is `data-checked`, for styling. */
export function Choice({ value, label, className, children }: ChoiceProps) {
  return (
    <Radio.Root
      value={value}
      {...(label ? { "aria-label": label, title: label } : {})}
      className={cn("cursor-pointer outline-none focus-visible:ring-3 focus-visible:ring-ring/50", className)}
    >
      {children}
    </Radio.Root>
  );
}

/** A row of text options in a sunken track; the picked one is a raised key. */
export function SegmentedChoices<Value extends string>(props: ChoiceGroupProps<Value>) {
  return <ChoiceGroup {...props} className={cn("inline-flex w-fit gap-0.5 rounded-lg border depth-well p-0.5", props.className)} />;
}

export const segmentClass =
  "flex h-8 items-center rounded-md border border-transparent px-3.5 text-sm font-medium text-muted-foreground transition-colors hover:text-foreground data-checked:depth-control data-checked:text-foreground";
