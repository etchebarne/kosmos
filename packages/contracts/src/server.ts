import { z } from "zod";
import { defineMethod } from "./method.ts";

export const ServerInfoSchema = z.object({
  version: z.string(),
  startedAt: z.iso.datetime(),
});
export type ServerInfo = z.infer<typeof ServerInfoSchema>;

export const serverInfo = defineMethod({
  name: "server.info",
  params: z.object({}),
  result: ServerInfoSchema,
});

/** The file, in the data directory, where a running server says how to reach it. */
export const SERVER_RUNTIME_FILE = "server.json";

/**
 * A running server, as it records itself once it accepts connections. The server outlives the
 * window that started it, so the next window finds it here instead of starting another.
 */
export const ServerRuntimeSchema = z.object({
  pid: z.number().int().positive(),
  port: z.number().int().positive(),
  token: z.string().min(1),
  /** Which build of the server this is; a window from another build replaces it. */
  build: z.string(),
});
export type ServerRuntime = z.infer<typeof ServerRuntimeSchema>;
