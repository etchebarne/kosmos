/** The identity hues in `styles/identity.css`, written out whole so Tailwind finds them. */
const IDENTITY_HUES = ["identity-1", "identity-2", "identity-3", "identity-4", "identity-5", "identity-6", "identity-7", "identity-8"] as const;

const VOWELS = new Set(["a", "e", "i", "o", "u", "y"]);

/** The words of a folder name: split at spaces, dashes, dots and underscores, and where camelCase turns. */
function nameWords(name: string): string[] {
  return name
    .replace(/([\p{Ll}\d])(\p{Lu})/gu, "$1 $2")
    .split(/[\s\-_.]+/)
    .filter((word) => /[\p{L}\d]/u.test(word));
}

/**
 * Two letters that stand for a folder: the initials of its first two words (`project-cube` → PC),
 * or for one word its first letter and the next consonant (`kosmos` → KS).
 */
export function monogram(name: string): string {
  const words = nameWords(name);
  const [first, second] = words.map((word) => [...word.replace(/[^\p{L}\d]/gu, "")]);
  if (!first || first.length === 0) return "?";
  if (second?.[0]) return (first[0]! + second[0]).toUpperCase();
  const consonant = first.slice(1).find((letter) => !VOWELS.has(letter.toLowerCase()));
  return (first[0]! + (consonant ?? first[1] ?? "")).toUpperCase();
}

/** The same hue for the same folder every time, on every client. */
export function identityHue(key: string): (typeof IDENTITY_HUES)[number] {
  let hash = 0;
  for (const char of key) hash = (Math.imul(hash, 31) + char.codePointAt(0)!) | 0;
  return IDENTITY_HUES[Math.abs(hash) % IDENTITY_HUES.length]!;
}
