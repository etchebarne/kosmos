import { join } from "node:path";
import { app, BrowserWindow, nativeTheme, type TitleBarOverlayOptions } from "electron";

/** Matches the renderer's title bar: `h-10`. */
const TITLE_BAR_HEIGHT = 40;

// The renderer's `--background` and `--muted-foreground` (Radix slate 1/11 dark, slate 2/11 light),
// so the window behind the page and the native window buttons match what the page paints.
const CHROME = {
  dark: { background: "#111113", symbols: "#b0b4ba" },
  light: { background: "#f9f9fb", symbols: "#60646c" },
} as const;

/** `outDir` is electron-vite's output root, holding `preload/` and `renderer/`. */
export function createMainWindow(outDir: string): BrowserWindow {
  const window = new BrowserWindow({
    width: 1280,
    height: 800,
    show: false,
    backgroundColor: chrome().background,
    // The page draws the title bar; the OS keeps its window buttons, so snapping, double-click to
    // maximize and the platform's own button layout all still work.
    titleBarStyle: "hidden",
    titleBarOverlay: titleBarOverlay(),
    trafficLightPosition: { x: 14, y: (TITLE_BAR_HEIGHT - 16) / 2 },
    webPreferences: {
      preload: join(outDir, "preload", "preload.cjs"),
      contextIsolation: true,
      sandbox: true,
      nodeIntegration: false,
    },
  });
  window.once("ready-to-show", () => window.show());
  followSystemTheme(window);
  if (!app.isPackaged) enableDevShortcuts(window);
  void loadRenderer(window, outDir);
  return window;
}

function chrome(): (typeof CHROME)[keyof typeof CHROME] {
  return nativeTheme.shouldUseDarkColors ? CHROME.dark : CHROME.light;
}

/** macOS draws its traffic lights itself; elsewhere the buttons are painted in our colors. */
function titleBarOverlay(): TitleBarOverlayOptions | boolean {
  if (process.platform === "darwin") return true;
  const { background, symbols } = chrome();
  return { color: background, symbolColor: symbols, height: TITLE_BAR_HEIGHT };
}

function followSystemTheme(window: BrowserWindow): void {
  const update = () => {
    window.setBackgroundColor(chrome().background);
    const overlay = titleBarOverlay();
    if (typeof overlay === "object") window.setTitleBarOverlay(overlay);
  };
  nativeTheme.on("updated", update);
  window.once("closed", () => nativeTheme.off("updated", update));
}

/** Without a menu bar there are no accelerators, so dev builds get reload and DevTools back. */
function enableDevShortcuts(window: BrowserWindow): void {
  window.webContents.on("before-input-event", (event, input) => {
    if (input.type !== "keyDown") return;
    const modifier = input.control || input.meta;
    if (input.key === "F12" || (modifier && input.shift && input.key.toLowerCase() === "i")) {
      window.webContents.toggleDevTools();
    } else if (modifier && input.key.toLowerCase() === "r") {
      window.webContents.reload();
    } else {
      return;
    }
    event.preventDefault();
  });
}

function loadRenderer(window: BrowserWindow, outDir: string): Promise<void> {
  const devServerUrl = process.env["ELECTRON_RENDERER_URL"];
  return devServerUrl
    ? window.loadURL(devServerUrl)
    : window.loadFile(join(outDir, "renderer", "index.html"));
}
