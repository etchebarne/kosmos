import { useState } from "react";
import { serverHost, useConnection } from "../../stores/connection-store.ts";
import { Button } from "../ui/button.tsx";
import { Input } from "../ui/input.tsx";

/**
 * Names the Kosmos server this app uses: one kept running on another machine, or the one on this
 * computer. A change is checked first; once it holds, the app reloads on the new server.
 */
export function ServerForm() {
  const connection = useConnection((state) => state.connection);
  const choose = useConnection((state) => state.choose);
  const [address, setAddress] = useState("");
  const [token, setToken] = useState("");
  const [busy, setBusy] = useState(false);
  const [refusal, setRefusal] = useState<string | null>(null);

  const move = async (remote: Parameters<typeof choose>[0]) => {
    setBusy(true);
    setRefusal(null);
    setRefusal(await choose(remote).catch((error: unknown) => (error instanceof Error ? error.message : String(error))));
    setBusy(false);
  };

  return (
    <div className="flex w-full max-w-md flex-col gap-4">
      <p className="text-sm text-muted-foreground">
        {connection?.remote ? `Using the server at ${serverHost(connection)}.` : "Using the server on this computer."}
      </p>
      <form
        className="flex flex-col gap-3"
        onSubmit={(event) => {
          event.preventDefault();
          void move({ address, token });
        }}
      >
        <label className="flex flex-col gap-1.5 text-sm font-medium">
          Address
          <Input value={address} onChange={(event) => setAddress(event.target.value)} placeholder="home.example.com or 100.64.0.7:7717" autoCapitalize="off" spellCheck={false} />
        </label>
        <label className="flex flex-col gap-1.5 text-sm font-medium">
          Token
          <Input type="password" value={token} onChange={(event) => setToken(event.target.value)} placeholder="From server-token in the server's data folder" autoComplete="off" />
        </label>
        <div className="flex items-center gap-2">
          <Button type="submit" disabled={busy || !address.trim() || !token.trim()}>
            Connect
          </Button>
          {connection?.remote && (
            <Button type="button" variant="secondary" disabled={busy} onClick={() => void move(null)}>
              Use this computer
            </Button>
          )}
        </div>
        {refusal && (
          <p role="alert" className="text-sm text-destructive-foreground">
            {refusal}
          </p>
        )}
      </form>
    </div>
  );
}
