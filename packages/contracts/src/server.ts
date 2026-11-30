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

/** Line the server prints on stdout once it accepts connections. */
export const ServerReadySchema = z.object({
  type: z.literal("ready"),
  port: z.number().int().positive(),
});
export type ServerReady = z.infer<typeof ServerReadySchema>;
