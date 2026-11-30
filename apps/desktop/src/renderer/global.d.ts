import type { KosmosBridge } from "../shared/bridge.ts";

declare global {
  interface Window {
    readonly kosmos: KosmosBridge;
  }
}
