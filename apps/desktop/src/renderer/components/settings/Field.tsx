import type { ReactNode } from "react";

interface FieldProps {
  readonly label: string;
  /** A control beside the heading, such as which variant the field edits. */
  readonly aside?: ReactNode;
  readonly children: ReactNode;
}

/** One setting: its name, and the control that changes it. */
export function Field({ label, aside, children }: FieldProps) {
  return (
    <section className="flex flex-col gap-3">
      <div className="flex items-end justify-between gap-4">
        <h3 className="text-sm font-medium">{label}</h3>
        {aside}
      </div>
      {children}
    </section>
  );
}
