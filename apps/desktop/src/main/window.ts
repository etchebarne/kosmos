import { join } from "node:path";
import { app, BrowserWindow, ipcMain, type IpcMainEvent, nativeTheme, type TitleBarOverlayOptions } from "electron";
import { IpcChannel, type WindowAppearance } from "../shared/bridge.ts";

/** Matches the renderer's title bar: `h-10`. */
const TITLE_BAR_HEIGHT = 40;

// The default theme's `--background` and `--muted-foreground`, for the moment before the page says
// which theme it is in.
const DEFAULT_APPEARANCE: WindowAppearance = { scheme: "dark", background: "#050506", symbols: "#a8abb2" };

/** `outDir` is electron-vite's output root, holding `preload/` and `renderer/`. */
export function createMainWindow(outDir: string): BrowserWindow {
  const window = new BrowserWindow({
    width: 1280,
    height: 800,
    show: false,
    backgroundColor: DEFAULT_APPEARANCE.background,
    // The page draws the title bar; the OS keeps its window buttons, so snapping, double-click to
    // maximize and the platform's own button layout all still work.
    titleBarStyle: "hidden",
    titleBarOverlay: titleBarOverlay(DEFAULT_APPEARANCE),
    trafficLightPosition: { x: 14, y: (TITLE_BAR_HEIGHT - 16) / 2 },
    webPreferences: {
      preload: join(outDir, "preload", "preload.cjs"),
      contextIsolation: true,
      sandbox: true,
      nodeIntegration: false,
    },
  });
  window.once("ready-to-show", () => window.show());
  followPageAppearance(window);
  enableZoomShortcuts(window);
  if (!app.isPackaged) enableDevShortcuts(window);
  void loadRenderer(window, outDir);
  return window;
}

/** macOS draws its traffic lights itself; elsewhere the buttons are painted in our colors. */
function titleBarOverlay({ background, symbols }: WindowAppearance): TitleBarOverlayOptions | boolean {
  if (process.platform === "darwin") return true;
  return { color: background, symbolColor: symbols, height: TITLE_BAR_HEIGHT };
}

/**
 * The page owns the theme; the window repaints its own parts. The scheme goes to `nativeTheme`, so
 * native menus follow it and, under "system", the page's `prefers-color-scheme` tracks the OS.
 */
function followPageAppearance(window: BrowserWindow): void {
  const listener = (event: IpcMainEvent, appearance: unknown) => {
    if (event.sender !== window.webContents || !isWindowAppearance(appearance)) return;
    nativeTheme.themeSource = appearance.scheme;
    window.setBackgroundColor(appearance.background);
    const overlay = titleBarOverlay(appearance);
    if (typeof overlay === "object") window.setTitleBarOverlay(overlay);
  };
  ipcMain.on(IpcChannel.windowAppearance, listener);
  window.once("closed", () => ipcMain.off(IpcChannel.windowAppearance, listener));
}

const HEX_COLOR = /^#[0-9a-f]{6}$/i;

function isWindowAppearance(value: unknown): value is WindowAppearance {
  if (typeof value !== "object" || value === null) return false;
  const { scheme, background, symbols } = value as Record<string, unknown>;
  return (
    (scheme === "system" || scheme === "light" || scheme === "dark") &&
    HEX_COLOR.test(String(background)) &&
    HEX_COLOR.test(String(symbols))
  );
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

/** Chromium's own zoom bounds, in its ±0.5 steps. */
const MIN_ZOOM_LEVEL = -3;
const MAX_ZOOM_LEVEL = 5;

/** The menu bar carried zoom's accelerators; without it, Ctrl +, - and 0 are handled here. */
function enableZoomShortcuts(window: BrowserWindow): void {
  window.webContents.on("before-input-event", (event, input) => {
    if (input.type !== "keyDown" || !(input.control || input.meta) || input.alt) return;
    const step = zoomStep(input);
    if (step === null) return;
    const { webContents } = window;
    const level = step === 0 ? 0 : webContents.getZoomLevel() + step;
    webContents.setZoomLevel(Math.min(MAX_ZOOM_LEVEL, Math.max(MIN_ZOOM_LEVEL, level)));
    event.preventDefault();
  });
}

/** +0.5 to zoom in, -0.5 out, 0 to reset; null for other keys. Shift is ignored, so Ctrl = and Ctrl + both zoom in. */
function zoomStep(input: Electron.Input): number | null {
  if (input.key === "=" || input.key === "+" || input.code === "NumpadAdd") return 0.5;
  if (input.key === "-" || input.key === "_" || input.code === "NumpadSubtract") return -0.5;
  if (input.key === "0" || input.code === "Numpad0") return 0;
  return null;
}

function loadRenderer(window: BrowserWindow, outDir: string): Promise<void> {
  const devServerUrl = process.env["ELECTRON_RENDERER_URL"];
  return devServerUrl
    ? window.loadURL(devServerUrl)
    : window.loadFile(join(outDir, "renderer", "index.html"));
}
