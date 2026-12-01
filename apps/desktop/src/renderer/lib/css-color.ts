let context: CanvasRenderingContext2D | null = null;

/**
 * Any CSS color as `#rrggbb`, for consumers that take nothing else: the window's own chrome, and
 * xterm. A theme's tokens may be P3 `color()` values or `var()` chains resolved to them.
 */
export function cssColorToHex(color: string): string {
  context ??= document.createElement("canvas").getContext("2d", { willReadFrequently: true });
  if (!context) return "#000000";
  context.clearRect(0, 0, 1, 1);
  context.fillStyle = "#000000";
  context.fillStyle = color.trim();
  context.fillRect(0, 0, 1, 1);
  const [red = 0, green = 0, blue = 0] = context.getImageData(0, 0, 1, 1).data;
  return `#${[red, green, blue].map((channel) => channel.toString(16).padStart(2, "0")).join("")}`;
}
