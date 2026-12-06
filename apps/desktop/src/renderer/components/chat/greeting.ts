/** What a new thread asks over its empty composer, picked for the hour and the day so it rarely repeats. */

type Lines = readonly string[];

const LATE_NIGHT: Lines = [
  "Still up?",
  "Late one tonight?",
  "What's keeping you up?",
  "One more thing?",
  "Night owl mode?",
  "3am ideas welcome.",
  "One. Last. Prompt.",
];

const MORNING: Lines = [
  "Good morning. What's first?",
  "What's first today?",
  "Where do we start today?",
  "Morning. What's the plan?",
  "Coffee first, then code?",
];

const AFTERNOON: Lines = [
  "What's next?",
  "What are we tackling?",
  "Afternoon plans?",
  "What's left for today?",
];

const EVENING: Lines = [
  "What's the plan tonight?",
  "Evening session?",
  "One last thing today?",
  "What are we wrapping up?",
];

const MONDAY: Lines = ["New week. What's first?", "Monday plans?", "Monday. Be gentle."];
const FRIDAY: Lines = ["Shipping anything today?", "Friday. What's left?", "Deploy on a Friday? Bold."];
const WEEKEND: Lines = ["Weekend project?", "What are we making?"];

const ANYTIME: Lines = [
  "What should we work on?",
  "Where do we start?",
  "What's on your mind?",
  "What are we building?",
  "What needs fixing?",
  "Got something for me?",
  "Another side quest?",
  "Who broke the build?",
  "Works on your machine?",
];

/**
 * A line for this moment: the time of day's own lines, the day's if it has some, and the ones that
 * fit any time. `seed` keeps the pick steady, so a tab doesn't change its question as it re-renders.
 */
export function greeting(now: Date, seed: string): string {
  const lines = [...linesForHour(now.getHours()), ...linesForDay(now.getDay()), ...ANYTIME];
  return lines[hash(seed) % lines.length]!;
}

function linesForHour(hour: number): Lines {
  if (hour < 5) return LATE_NIGHT;
  if (hour < 12) return MORNING;
  if (hour < 18) return AFTERNOON;
  if (hour < 22) return EVENING;
  return LATE_NIGHT;
}

function linesForDay(day: number): Lines {
  if (day === 1) return MONDAY;
  if (day === 5) return FRIDAY;
  if (day === 0 || day === 6) return WEEKEND;
  return [];
}

/** A small string hash (FNV-1a), enough to spread tabs across the lines. */
function hash(text: string): number {
  let value = 0x811c9dc5;
  for (let index = 0; index < text.length; index++) value = Math.imul(value ^ text.charCodeAt(index), 0x01000193);
  return value >>> 0;
}
