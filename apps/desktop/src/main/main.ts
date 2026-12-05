import { join } from "node:path";
import { app, Menu } from "electron";
import { registerIpc } from "./ipc.ts";
import { createServerChoice } from "./server-choice.ts";
import { connectServer } from "./server-process.ts";
import { createMainWindow } from "./window.ts";

// Dev builds get their own identity, so their state never touches an installed Kosmos.
app.setName(app.isPackaged ? "Kosmos" : "Kosmos Dev");

async function boot(): Promise<void> {
  await app.whenReady();
  // The title bar is ours now, so there's no menu bar to hang one on. macOS keeps its menu: that's
  // where copy, paste and quit live there.
  if (process.platform !== "darwin") Menu.setApplicationMenu(null);
  const mainDir = import.meta.dirname;
  const dataDir = app.getPath("userData");
  registerIpc(await createServerChoice({ dataDir, env: process.env, local: () => connectServer(join(mainDir, "server.js"), dataDir) }));
  createMainWindow(join(mainDir, ".."));
}

app.on("window-all-closed", () => app.quit());

boot().catch((error: unknown) => {
  console.error(error);
  app.exit(1);
});
