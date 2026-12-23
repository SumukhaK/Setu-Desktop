import { statusLabel } from "./status";
import type { DaemonStatus } from "./status";

export function StatusStrip({ status }: { status: DaemonStatus | null }) {
  return (
    <div className="notice" role="status" aria-live="polite">
      {status === null ? "Checking…" : statusLabel(status)}
    </div>
  );
}
