/** Choices that come out the same on every run, so the cases built from them can be committed. */
export interface Choices {
  chance(probability: number): boolean;
  below(limit: number): number;
  of<Value>(values: readonly Value[]): Value;
}

/** Mulberry32. */
export function seededChoices(seed: number): Choices {
  let state = seed >>> 0;
  const next = (): number => {
    state = (state + 0x6d2b79f5) >>> 0;
    let mixed = Math.imul(state ^ (state >>> 15), state | 1);
    mixed ^= mixed + Math.imul(mixed ^ (mixed >>> 7), mixed | 61);
    return ((mixed ^ (mixed >>> 14)) >>> 0) / 4294967296;
  };
  const below = (limit: number): number => Math.floor(next() * limit);
  return { chance: (probability) => next() < probability, below, of: (values) => values[below(values.length)]! };
}
