import { useEffect, useRef, useState } from "react";

import type { SignOutOutcome } from "./corporatePort";

function signOutMessage(outcome: SignOutOutcome): string | null {
  switch (outcome.outcome) {
    case "signed_out":
      return null;
    case "signed_out_not_owned":
      return "Signed out. Setu is using a service it can't restart, and that service keeps your sign-in until it stops. Restart this computer to clear it.";
    case "in_progress":
      return "Finish or cancel the browser sign-in first.";
    case "failed":
      return "Couldn't sign out. Try again.";
  }
}

/**
 * Sign out of the organization on this computer. Stays mounted while signed
 * out, because that is when the attached-service warning matters.
 */
export function SignOut({
  signedIn,
  liveDeviceIds,
  onSignOut,
}: {
  signedIn: boolean;
  liveDeviceIds: readonly string[];
  onSignOut: () => Promise<SignOutOutcome>;
}) {
  const [confirming, setConfirming] = useState(false);
  const [pending, setPending] = useState(false);
  const [message, setMessage] = useState<string | null>(null);
  const cancelRef = useRef<HTMLButtonElement>(null);

  // A sign-in that goes away while the question is open answers it; the
  // dialog must not come back at the next sign-in.
  if (!signedIn && confirming) {
    setConfirming(false);
  }

  useEffect(() => {
    if (!confirming) {
      return;
    }
    cancelRef.current?.focus();
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        setConfirming(false);
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => {
      window.removeEventListener("keydown", onKeyDown);
    };
  }, [confirming]);

  async function signOut() {
    setConfirming(false);
    setPending(true);
    setMessage(null);
    try {
      setMessage(signOutMessage(await onSignOut()));
    } catch {
      setMessage(signOutMessage({ outcome: "failed" }));
    } finally {
      setPending(false);
    }
  }

  const count = liveDeviceIds.length;
  return (
    <>
      {signedIn && (
        <button
          type="button"
          className="button secondary"
          disabled={pending}
          onClick={() => {
            if (count === 0) {
              void signOut();
            } else {
              setConfirming(true);
            }
          }}
        >
          {pending ? "Signing out…" : "Sign out"}
        </button>
      )}
      {message !== null && (
        <p role="alert" className="notice warning">
          {message}
        </p>
      )}
      {confirming && (
        <div
          role="alertdialog"
          aria-labelledby="sign-out-title"
          aria-describedby="sign-out-body"
          className="dialog"
        >
          <div className="dialog-head">
            <h2 id="sign-out-title">Sign out?</h2>
          </div>
          <div className="dialog-body">
            <div id="sign-out-body">
              <p>{`${String(count)} live session${count === 1 ? "" : "s"} will end:`}</p>
              <ul>
                {liveDeviceIds.map((id) => (
                  <li key={id}>{id}</li>
                ))}
              </ul>
            </div>
            <div className="dialog-actions">
              <button
                type="button"
                className="button primary danger"
                onClick={() => {
                  void signOut();
                }}
              >
                End sessions and sign out
              </button>
              <button
                ref={cancelRef}
                type="button"
                className="button quiet"
                onClick={() => {
                  setConfirming(false);
                }}
              >
                Cancel
              </button>
            </div>
          </div>
        </div>
      )}
    </>
  );
}
