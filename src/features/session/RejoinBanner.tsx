import { useEffect, useState } from "react";

import type { Clock } from "../../state/clock";
import type { LiveSession } from "../../state/sessionStore";
import { attachmentOf } from "../adb/adbStatus";
import type { AdbSnapshot, Attachment } from "../adb/adbStatus";
import type { WorkspaceMode } from "../corporate/corporatePort";
import { nextWakeAt, rejoinViewOf } from "./rejoinMachine";

export function RejoinBanner({
  session,
  adb,
  clock,
  mode = "solo",
}: {
  session: LiveSession;
  adb: AdbSnapshot | null;
  clock: Clock;
  mode?: WorkspaceMode;
}) {
  const [dismissed, setDismissed] = useState<ReadonlySet<string>>(() => new Set<string>());
  const [tick, redraw] = useState(0);
  const attachment = attachmentOf(session.adbAddr, adb);
  const [attachmentState, setAttachmentState] = useState<{
    previous: Attachment;
    attachedSince: number | null;
  }>(() => ({
    previous: attachment,
    attachedSince: attachment === "attached" ? clock.now() : null,
  }));

  // React's "adjusting state when a prop changes" pattern: both the previous
  // attachment and the time it became attached live in one state slot, and a
  // change is applied during render. No effect, no ref read during render. A
  // `device` row that was already there before the loss keeps its old time.
  if (attachmentState.previous !== attachment) {
    setAttachmentState({
      previous: attachment,
      attachedSince: attachment === "attached" ? clock.now() : null,
    });
  }

  const view = rejoinViewOf(session, clock.now(), dismissed, attachmentState.attachedSince);

  // The only moment the view can change without an event is the 10 s holding
  // boundary. One timeout, cleared whenever the session's tunnels change. The
  // tick is a dependency, so a redraw that fires just short of the boundary
  // re-evaluates `nextWakeAt` and arms the missing last timer instead of
  // waiting for the next event (UK-04).
  useEffect(() => {
    const wake = nextWakeAt(session, clock.now());
    if (wake === null) {
      return;
    }
    const timer = setTimeout(
      () => {
        redraw((current) => current + 1);
      },
      Math.max(0, wake - clock.now()),
    );
    return () => {
      clearTimeout(timer);
    };
  }, [session, clock, tick]);

  if (view.kind === "holding") {
    const suffix = attachment === "attached" ? " Local ADB is still attached." : "";
    return (
      <p role="status" className="notice warning">
        {`Phone connection interrupted. Setu is holding this session while it reconnects.${suffix}`}
      </p>
    );
  }

  if (view.kind === "lost") {
    return (
      <div role="alert" className="notice warning">
        <p>
          {mode === "corporate" && view.refused
            ? "The connection was refused and won't be restored. Your organization may have changed your access. Disconnect, then connect again from Devices."
            : "The phone is unreachable. ADB will need to reattach when it's back."}
        </p>
        <button
          type="button"
          className="button quiet"
          onClick={() => {
            setDismissed((current) => new Set(current).add(view.tunnelId));
          }}
        >
          Dismiss
        </button>
      </div>
    );
  }

  return null;
}
