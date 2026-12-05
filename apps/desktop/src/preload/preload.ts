import { contextBridge, ipcRenderer, webUtils } from "electron";
import { IpcChannel, type KosmosBridge } from "../shared/bridge.ts";

const bridge: KosmosBridge = {
  serverConnection: () => ipcRenderer.invoke(IpcChannel.serverConnection),
  chooseServer: (remote) => ipcRenderer.invoke(IpcChannel.chooseServer, remote),
  setWindowAppearance: (appearance) => ipcRenderer.send(IpcChannel.windowAppearance, appearance),
  pickFolder: () => ipcRenderer.invoke(IpcChannel.pickFolder),
  pathForFile: (file) => webUtils.getPathForFile(file),
};

contextBridge.exposeInMainWorld("kosmos", bridge);
