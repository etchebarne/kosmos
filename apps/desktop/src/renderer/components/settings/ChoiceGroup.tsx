import { Radio, RadioGroup } from "@ui-sdk/react/radio";
import { SegmentedControl, SegmentedControlItem } from "@ui-sdk/react/segmented-control";
import type { ReactNode } from "react";
import { cn } from "@/lib/class-names";

interface ChoiceGroupProps<Value extends string> {
  readonly label: string;
  readonly value: Value;
  onChange(value: Value): void;
  readonly className?: string;
  readonly children: ReactNode;
}

/** One of several options shown as pictures, such as themes, picked by clicking or with the arrow keys. Options are `Choice`s. */
export function ChoiceGroup<Value extends string>({ label, value, onChange, className, children }: ChoiceGroupProps<Value>) {
  return (
    <RadioGroup aria-label={label} value={value} onValueChange={(next) => next !== null && onChange(next as Value)} className={cn(className)}>
      {children}
    </RadioGroup>
  );
}

/** Checked state is `data-checked`, for styling. */
export function Choice({ value, className, children }: { readonly value: string; readonly className?: string; readonly children: ReactNode }) {
  return (
    <Radio value={value} className={cn("cursor-pointer outline-none focus-visible:ring-3 focus-visible:ring-ring/50", className)}>
      {children}
    </Radio>
  );
}

/** A row of text options in a sunken track; the picked one is a raised key. Options are `SegmentedChoice`s. */
export function SegmentedChoices<Value extends string>({ label, value, onChange, className, children }: ChoiceGroupProps<Value>) {
  return (
    <SegmentedControl
      aria-label={label}
      value={value}
      onValueChange={(next) => next !== null && onChange(next as Value)}
      className={cn("inline-flex w-fit gap-0.5 rounded-lg border depth-well p-0.5", className)}
    >
      {children}
    </SegmentedControl>
  );
}

export function SegmentedChoice({ value, className, children }: { readonly value: string; readonly className?: string; readonly children: ReactNode }) {
  return (
    <SegmentedControlItem
      value={value}
      className={cn(
        "flex h-8 cursor-pointer items-center rounded-md border border-transparent px-3.5 text-sm font-medium text-muted-foreground transition-colors outline-none hover:text-foreground focus-visible:ring-3 focus-visible:ring-ring/50 data-checked:depth-control data-checked:text-foreground",
        className,
      )}
    >
      {children}
    </SegmentedControlItem>
  );
}
