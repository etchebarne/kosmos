import { serverHost, useConnection } from "../../stores/connection-store.ts";
import { Spinner } from "../ui/spinner.tsx";
import { TitleBar } from "../window/TitleBar.tsx";
import { ServerForm } from "./ServerForm.tsx";

/** Shown in place of the app while a server on another machine has yet to answer; it keeps trying. */
export function ServerUnreachableScreen() {
  const connection = useConnection((state) => state.connection);
  if (!connection) return null;
  return (
    <div className="flex h-screen flex-col">
      <TitleBar />
      <main className="flex flex-1 flex-col items-center justify-center gap-8 pb-10">
        <div className="flex flex-col items-center gap-2 text-center">
          <h1 className="text-2xl font-semibold tracking-tight">Can't reach the Kosmos server</h1>
          <p className="flex items-center gap-2 text-sm text-muted-foreground">
            <Spinner label="Trying again" className="size-3.5" />
            Still trying {serverHost(connection)}
          </p>
        </div>
        <ServerForm />
      </main>
    </div>
  );
}
