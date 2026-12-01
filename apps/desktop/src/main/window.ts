import { join } from "node:path";
import { app, BrowserWindow, nativeTheme, type TitleBarOverlayOptions } from "electron";

/** Matches the renderer's title bar: `h-10`. */
const TITLE_BAR_HEIGHT = 40;

// The renderer's `--background` and `--muted-foreground` (gray 1 and 11 in palette.css), so the
// window behind the page and the native window buttons match what the page paints.
const CHROME = { background: "#050506", symbols: "#a8abb2" } as const;

/** `outDir` is electron-vite's output root, holding `preload/` and `renderer/`. */
export function createMainWindow(outDir: string): BrowserWindow {
  // The app is dark only; native menus, dialogs and scrollbars should be too.
  nativeTheme.themeSource = "dark";
  const window = new BrowserWindow({
    width: 1280,
    height: 800,
    show: false,
    backgroundColor: CHROME.background,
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
  if (!app.isPackaged) enableDevShortcuts(window);
  void loadRenderer(window, outDir);
  return window;
}

/** macOS draws its traffic lights itself; elsewhere the buttons are painted in our colors. */
function titleBarOverlay(): TitleBarOverlayOptions | boolean {
  if (process.platform === "darwin") return true;
  return { color: CHROME.background, symbolColor: CHROME.symbols, height: TITLE_BAR_HEIGHT };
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
