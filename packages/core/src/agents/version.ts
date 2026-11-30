const VERSION_PATTERN = /\d+\.\d+\.\d+/;

/** Pulls the first `x.y.z` out of whatever a CLI prints, e.g. `codex-cli 0.165.0`. */
export function parseVersion(text: string): string | null {
  return VERSION_PATTERN.exec(text)?.[0] ?? null;
}

export function compareVersions(left: string, right: string): number {
  const a = left.split(".").map(Number);
  const b = right.split(".").map(Number);
  for (let index = 0; index < 3; index++) {
    const difference = (a[index] ?? 0) - (b[index] ?? 0);
    if (difference !== 0) return Math.sign(difference);
  }
  return 0;
}

export function isNewer(candidate: string, current: string): boolean {
  return compareVersions(candidate, current) > 0;
}
