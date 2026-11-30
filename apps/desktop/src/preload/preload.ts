import { contextBridge, ipcRenderer } from "electron";
import { IpcChannel, type KosmosBridge } from "../shared/bridge.ts";

const bridge: KosmosBridge = {
  serverConnection: () => ipcRenderer.invoke(IpcChannel.serverConnection),
};

contextBridge.exposeInMainWorld("kosmos", bridge);
