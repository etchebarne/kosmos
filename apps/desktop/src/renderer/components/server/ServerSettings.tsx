import { Field } from "../settings/Field.tsx";
import { ServerForm } from "./ServerForm.tsx";

export function ServerSettings() {
  return (
    <Field label="Kosmos server">
      <ServerForm />
      <p className="max-w-prose text-sm text-muted-foreground">
        A server kept running on another machine holds your threads and runs your agents there, so they keep working while this computer is off and every device sees the same work. Projects, files and agents are then that machine's.
      </p>
    </Field>
  );
}
