import { type ClassValue, clsx } from "clsx";
import { extendTailwindMerge } from "tailwind-merge";

/**
 * The type scale's own sizes (`--text-*` in index.css). Unless they're named here, a `text-label`
 * reads as a color and silently drops the `text-primary-foreground` beside it.
 */
const mergeClasses = extendTailwindMerge({
  extend: { classGroups: { "font-size": [{ text: ["caption", "label", "title", "heading", "display", "unit"] }] } },
});

/** Joins class names, letting later Tailwind classes override earlier ones. */
export function cn(...inputs: ClassValue[]): string {
  return mergeClasses(clsx(inputs));
}
