/** Where a standing server listens unless it was told otherwise. */
const STANDING_PORT = 7717;

/**
 * The WebSocket addresses a typed server address may mean, likeliest first. A bare `host` or
 * `host:port` is tried over TLS and then plain, since a server inside a VPN often has no certificate.
 */
export function serverUrls(address: string): string[] {
  const typed = address.trim();
  if (!typed) return [];
  const scheme = /^([a-z][a-z0-9+.-]*):\/\//i.exec(typed)?.[1]?.toLowerCase();
  const schemes = scheme ? [SCHEMES[scheme]] : ["wss", "ws"];
  const rest = scheme ? typed.slice(scheme.length + 3) : typed;
  return schemes.flatMap((known) => (known ? urlWith(known, rest) : []));
}

const SCHEMES: Readonly<Record<string, string | undefined>> = { ws: "ws", wss: "wss", http: "ws", https: "wss" };

function urlWith(scheme: string, rest: string): string[] {
  try {
    const url = new URL(`${scheme}://${rest}`);
    // A port the scheme implies reads back empty, so whether one was typed is asked of the text.
    if (!/:\d+$/.test(rest.split("/")[0]!)) url.port = String(STANDING_PORT);
    return [`${url.protocol}//${url.host}`];
  } catch {
    return [];
  }
}
