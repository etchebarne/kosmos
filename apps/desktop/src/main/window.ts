import { join } from "node:path";
import { BrowserWindow, nativeTheme } from "electron";

// The renderer's `--background` (Radix slate 1 dark, slate 2 light), shown before it paints.
const BACKGROUND = { dark: "#111113", light: "#f9f9fb" } as const;

/** `outDir` is electron-vite's output root, holding `preload/` and `renderer/`. */
export function createMainWindow(outDir: string): BrowserWindow {
  const window = new BrowserWindow({
    width: 1280,
    height: 800,
    show: false,
    backgroundColor: nativeTheme.shouldUseDarkColors ? BACKGROUND.dark : BACKGROUND.light,
    webPreferences: {
      preload: join(outDir, "preload", "preload.cjs"),
      contextIsolation: true,
      sandbox: true,
      nodeIntegration: false,
    },
  });
  window.once("ready-to-show", () => window.show());
  void loadRenderer(window, outDir);
  return window;
}

function loadRenderer(window: BrowserWindow, outDir: string): Promise<void> {
  const devServerUrl = process.env["ELECTRON_RENDERER_URL"];
  return devServerUrl
    ? window.loadURL(devServerUrl)
    : window.loadFile(join(outDir, "renderer", "index.html"));
}
