import { Server } from "lucide-react";
import { serverHost, useConnection } from "../../stores/connection-store.ts";
import { Spinner } from "../ui/spinner.tsx";
import { StatusBarItem } from "../window/StatusBar.tsx";

/** Which other machine the app is working on, and whether it can be reached. Absent on this computer's own server while it answers. */
export function ConnectionItem({ onOpen }: { onOpen(): void }) {
  const connection = useConnection((state) => state.connection);
  const connected = useConnection((state) => state.connected);
  if (!connection || (connected && !connection.remote)) return null;
  return (
    <StatusBarItem onClick={onOpen} title="Server settings">
      {connected ? <Server /> : <Spinner label="Reconnecting" className="size-3" />}
      <span className="truncate">{connected ? serverHost(connection) : "Reconnecting…"}</span>
    </StatusBarItem>
  );
}
