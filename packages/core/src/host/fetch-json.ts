export interface JsonRequest {
  readonly method?: "GET" | "POST";
  readonly headers: Readonly<Record<string, string>>;
  readonly body?: string;
  readonly timeoutMs: number;
}

export type JsonResponse =
  | { readonly kind: "response"; readonly status: number; readonly body: unknown; readonly retryAfter: string | null }
  | { readonly kind: "network"; readonly message: string };

/** One request whose failures are values: a body that isn't JSON is `null`, an unreachable host is `network`. */
export async function fetchJson(url: string, request: JsonRequest): Promise<JsonResponse> {
  try {
    const response = await fetch(url, {
      method: request.method ?? "GET",
      headers: request.headers,
      ...(request.body === undefined ? {} : { body: request.body }),
      credentials: "omit",
      signal: AbortSignal.timeout(request.timeoutMs),
    });
    const text = await response.text();
    return { kind: "response", status: response.status, body: parseJson(text), retryAfter: response.headers.get("retry-after") };
  } catch (error) {
    return { kind: "network", message: error instanceof Error ? error.message : String(error) };
  }
}

function parseJson(text: string): unknown {
  try {
    return JSON.parse(text);
  } catch {
    return null;
  }
}
