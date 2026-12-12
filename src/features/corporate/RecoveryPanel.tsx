import type { Recovery } from "./endStates";

/** A typed recovery message with at most one manual action. Never retries. */
export function RecoveryPanel({
  recovery,
  onSignIn,
}: {
  recovery: Recovery;
  onSignIn?: () => void;
}) {
  return (
    <div role="alert" className="notice">
      <p>{recovery.message}</p>
      {recovery.action === "sign_in" && onSignIn !== undefined && (
        <button type="button" className="button secondary" onClick={onSignIn}>
          Sign in via SSO
        </button>
      )}
    </div>
  );
}
