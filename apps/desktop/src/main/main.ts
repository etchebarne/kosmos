import { join } from "node:path";
import { app } from "electron";
import { registerIpc } from "./ipc.ts";
import { startServer } from "./server-process.ts";
import { createMainWindow } from "./window.ts";

// Dev builds get their own identity, so their state never touches an installed Kosmos.
app.setName(app.isPackaged ? "Kosmos" : "Kosmos Dev");

async function boot(): Promise<void> {
  await app.whenReady();
  const mainDir = import.meta.dirname;
  const server = await startServer(join(mainDir, "server.js"), app.getPath("userData"));
  app.once("will-quit", () => server.stop());
  registerIpc(server.connection);
  createMainWindow(join(mainDir, ".."));
}

app.on("window-all-closed", () => app.quit());

boot().catch((error: unknown) => {
  console.error(error);
  app.exit(1);
});
