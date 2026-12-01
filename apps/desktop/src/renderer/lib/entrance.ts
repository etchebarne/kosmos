import type { CSSProperties } from "react";

interface Rise {
  /** How far below its place it starts, in px. */
  readonly from?: number;
  readonly delay?: number;
}

/** The inline variables for a `rise-in` element. */
export function rise({ from, delay }: Rise): CSSProperties {
  return {
    ...(from === undefined ? {} : { "--rise": `${from}px` }),
    ...(delay === undefined ? {} : { "--rise-delay": `${delay}ms` }),
  } as CSSProperties;
}
