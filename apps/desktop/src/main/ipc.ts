import { ipcMain } from "electron";
import { IpcChannel, type ServerConnection } from "../shared/bridge.ts";

export function registerIpc(connection: ServerConnection): void {
  ipcMain.handle(IpcChannel.serverConnection, () => connection);
}
