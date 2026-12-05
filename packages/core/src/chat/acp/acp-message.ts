/** Anything an ACP agent sends, read structurally: every agent bends the protocol's shapes its own way. */
export type Json = Readonly<Record<string, unknown>>;

export function record(value: unknown): Json {
  return typeof value === "object" && value !== null && !Array.isArray(value) ? (value as Json) : {};
}

export function list(value: unknown): Json[] {
  return Array.isArray(value) ? value.filter((entry): entry is Json => typeof entry === "object" && entry !== null) : [];
}

export function text(value: unknown): string {
  return typeof value === "string" ? value : "";
}

export function optional(value: unknown): string | null {
  return typeof value === "string" ? value : null;
}
