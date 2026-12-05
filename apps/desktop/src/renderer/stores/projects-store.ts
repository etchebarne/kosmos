import type { Project } from "@kosmos/contracts";
import { create } from "zustand";
import { onServerReturn, serverClient, serverConnection } from "../lib/server.ts";
import { useFolderPicker } from "./folder-picker-store.ts";

interface ProjectsState {
  readonly projects: readonly Project[];
  load(): Promise<void>;
  /** Adds the folder and answers with it; null when it isn't one. */
  add(path: string): Promise<Project | null>;
  /** Asks for a folder on the server's machine, with the OS dialog when that is this one, and adds what's picked. */
  pick(): Promise<Project | null>;
  remove(path: string): void;
}

let loading: Promise<void> | null = null;

export const useProjects = create<ProjectsState>((set, get) => ({
  projects: [],
  load() {
    loading ??= (async () => {
      const client = await serverClient();
      const read = async () => set({ projects: await client.call("projects.list", {}) });
      client.on("projects.changed", (projects) => set({ projects }));
      onServerReturn(() => void read());
      await read();
    })();
    return loading;
  },
  async add(path) {
    try {
      return await (await serverClient()).call("projects.add", { path });
    } catch {
      return null;
    }
  },
  async pick() {
    const { remote } = await serverConnection();
    const path = await (remote ? useFolderPicker.getState().ask() : window.kosmos.pickFolder());
    return path ? get().add(path) : null;
  },
  remove(path) {
    set({ projects: get().projects.filter((project) => project.path !== path) });
    void serverClient().then((client) => client.call("projects.remove", { path }));
  },
}));
