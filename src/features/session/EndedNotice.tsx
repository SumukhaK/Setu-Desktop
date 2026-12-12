import { useRef, useState } from "react";

import type { EndedSession } from "../../state/sessionStore";
import { RecoveryPanel } from "../corporate/RecoveryPanel";
import type { Recovery } from "../corporate/endStates";
import { recoveryOf } from "../corporate/endStates";
import type { WorkspaceMode } from "../corporate/corporatePort";
import type { ConnectOutcome } from "../pair/pairPort";

const UNREACHABLE = "Couldn't reach the Setu service. Try again.";

function sentenceOf(ended: EndedSession, mode: WorkspaceMode): string | null {
  switch (ended.reason) {
    case "closed":
      return null;
    case "peer_closed":
      return ended.peerReason === null
        ? "The session was ended on the phone."
        : `The session was ended on the phone. Reason: ${ended.peerReason}`;
    case "session_expired":
      return mode === "corporate"
        ? "Your organization's session time limit was reached."
        : "The session time limit was reached.";
    case "error":
      return "The connection to the phone ended unexpectedly.";
  }
}

export function EndedNotice({
  ended,
  canReconnect,
  reconnect,
  onDismiss,
  mode = "solo",
  onSignIn,
}: {
  ended: EndedSession;
  canReconnect: boolean;
  reconnect: (deviceId: string) => Promise<ConnectOutcome>;
  onDismiss: (sessionId: string) => void;
  mode?: WorkspaceMode;
  onSignIn?: () => void;
}) {
  const [pending, setPending] = useState(false);
  const [recovery, setRecovery] = useState<Recovery | null>(null);
  const inFlight = useRef(false);
  const sentence = sentenceOf(ended, mode);

  if (sentence === null) {
    return null;
  }

  const handleReconnect = (): void => {
    if (inFlight.current || ended.deviceId === null) {
      return;
    }
    inFlight.current = true;
    setPending(true);
    setRecovery(null);
    void reconnect(ended.deviceId).then(
      (outcome) => {
        inFlight.current = false;
        setPending(false);
        if (outcome.outcome !== "connected") {
          setRecovery(recoveryOf(outcome, mode));
        }
      },
      () => {
        inFlight.current = false;
        setPending(false);
        setRecovery({ message: UNREACHABLE, action: null });
      },
    );
  };

  return (
    <>
      <div role="alert" className="notice warning">
        <div>
          <p>{sentence}</p>
        </div>
        {canReconnect && ended.deviceId !== null && (
          <button
            type="button"
            className="button primary"
            disabled={pending}
            onClick={handleReconnect}
          >
            {pending ? "Reconnecting…" : "Reconnect"}
          </button>
        )}
        <button
          type="button"
          className="button quiet"
          onClick={() => {
            onDismiss(ended.sessionId);
          }}
        >
          Dismiss
        </button>
      </div>
      {recovery !== null && <RecoveryPanel recovery={recovery} onSignIn={onSignIn} />}
    </>
  );
}
