import { BrowserWindow, dialog, ipcMain, type IpcMainInvokeEvent } from "electron";
import { IpcChannel, type RemoteServer } from "../shared/bridge.ts";
import type { ServerChoice } from "./server-choice.ts";

export function registerIpc(servers: ServerChoice): void {
  ipcMain.handle(IpcChannel.serverConnection, () => servers.connection());
  ipcMain.handle(IpcChannel.chooseServer, (event, remote: unknown) => chooseServer(servers, event, remote));
  ipcMain.handle(IpcChannel.pickFolder, pickFolder);
}

/** Every window is on the same server, so once it changes they all start over on the new one. */
async function chooseServer(servers: ServerChoice, event: IpcMainInvokeEvent, remote: unknown): Promise<string | null> {
  if (remote !== null && !isRemoteServer(remote)) return "That isn't a server address and a token.";
  const refusal = await servers.choose(remote);
  if (refusal) return refusal;
  // After the answer is on its way, so the page that asked isn't torn down under it.
  setImmediate(() => BrowserWindow.getAllWindows().forEach((window) => window.webContents.reload()));
  return null;
}

function isRemoteServer(value: unknown): value is RemoteServer {
  if (typeof value !== "object" || value === null) return false;
  const { address, token } = value as Record<string, unknown>;
  return typeof address === "string" && typeof token === "string";
}

/** The OS folder dialog, attached to the window that asked. */
async function pickFolder(event: IpcMainInvokeEvent): Promise<string | null> {
  const window = BrowserWindow.fromWebContents(event.sender);
  const options = { properties: ["openDirectory", "createDirectory"] as ("openDirectory" | "createDirectory")[] };
  const result = await (window ? dialog.showOpenDialog(window, options) : dialog.showOpenDialog(options));
  return result.canceled ? null : (result.filePaths[0] ?? null);
}
