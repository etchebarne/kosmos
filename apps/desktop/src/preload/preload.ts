import { contextBridge, ipcRenderer } from "electron";
import { IpcChannel, type KosmosBridge } from "../shared/bridge.ts";

const bridge: KosmosBridge = {
  serverConnection: () => ipcRenderer.invoke(IpcChannel.serverConnection),
  setWindowAppearance: (appearance) => ipcRenderer.send(IpcChannel.windowAppearance, appearance),
};

contextBridge.exposeInMainWorld("kosmos", bridge);
