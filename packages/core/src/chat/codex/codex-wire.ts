/** Anything Codex sends, read structurally: its generated shapes change with every release. */
export type Wire = Readonly<Record<string, unknown>>;

export function record(value: unknown): Wire {
  return typeof value === "object" && value !== null && !Array.isArray(value) ? (value as Wire) : {};
}

export function records(value: unknown): Wire[] {
  return Array.isArray(value) ? value.filter((entry): entry is Wire => typeof entry === "object" && entry !== null) : [];
}

export function text(value: unknown): string {
  return typeof value === "string" ? value : "";
}

export function optional(value: unknown): string | null {
  return typeof value === "string" ? value : null;
}

export function strings(value: unknown): string[] {
  return Array.isArray(value) ? value.filter((entry): entry is string => typeof entry === "string") : [];
}

export function numeric(value: unknown): number | null {
  return typeof value === "number" && Number.isFinite(value) ? value : null;
}

/** A table's own entry for a name Codex chose, so that `constructor` finds nothing rather than an inherited one. */
export function lookup<T>(table: Readonly<Record<string, T>>, key: string): T | undefined {
  return Object.hasOwn(table, key) ? table[key] : undefined;
}
