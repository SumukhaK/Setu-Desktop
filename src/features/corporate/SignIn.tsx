import { Icon } from "../../app/Icon";
import type { CorporateProblem, SignInOutcome } from "./corporatePort";

/** The one copy for each sign-in outcome or configuration problem. */
export function signInMessage(
  outcome: SignInOutcome | null,
  problem: CorporateProblem | null,
  needsSignIn: boolean,
): string | null {
  switch (outcome?.outcome) {
    case undefined:
      break;
    case "signed_in":
      return null;
    case "save_failed":
      return "Signed in, but the token could not be saved; you may need to sign in again after restart.";
    case "in_progress":
      return "Waiting for your browser…";
    case "cancelled":
      return "Sign-in was cancelled.";
    case "expired":
      return "Your corporate session expired. Sign in via SSO to resume.";
    case "invalid_token":
      return "Your corporate token is invalid. Sign in via SSO to recover.";
    case "different_subject":
      return "Signed in as a different user. End current sessions to switch.";
    case "daemon_error":
      return "Setu couldn't validate the token. Try again or contact your administrator.";
    default:
      return "Couldn't sign in. Try again.";
  }
  if (problem === "expired" || (needsSignIn && problem === null)) {
    return "Your corporate session expired. Sign in via SSO to resume.";
  }
  if (problem === "invalid_token") {
    return "Your corporate token is invalid. Sign in via SSO to recover.";
  }
  if (problem === "daemon") {
    return "Setu couldn't validate the token. Try again or contact your administrator.";
  }
  return null;
}

export function SignIn({
  org,
  relay,
  starting,
  busy,
  needsSignIn,
  problem,
  outcome,
  onSignIn,
}: {
  org: string | null;
  relay: string | null;
  starting: boolean;
  busy: boolean;
  needsSignIn: boolean;
  problem: CorporateProblem | null;
  outcome: SignInOutcome | null;
  onSignIn: () => void;
}) {
  const message = signInMessage(outcome, problem, needsSignIn);
  const signedIn = outcome?.outcome === "save_failed" ? outcome.subject : null;
  const waiting = busy || outcome?.outcome === "in_progress";

  return (
    <section className="card standard-card identity-card">
      <div className="feature-icon">
        <Icon name="shield" size={24} />
      </div>
      <h2>Sign in with your organization</h2>
      <p className="muted">
        Setu opens your browser to sign in. The browser binds your organization token to this
        computer's Setu key, and this page never handles it.
      </p>
      <dl className="detail-list">
        <div>
          <dt>Organization</dt>
          <dd>{org ?? "Your organization"}</dd>
        </div>
        <div>
          <dt>Relay</dt>
          <dd>{relay ?? "Managed relay"}</dd>
        </div>
        <div>
          <dt>Policy</dt>
          <dd>Policy configured · Managed by your organization.</dd>
        </div>
      </dl>
      <button
        type="button"
        className="button primary"
        disabled={starting || waiting}
        onClick={onSignIn}
      >
        <Icon name="shield" />
        Sign in via SSO
      </button>
      {starting && <p role="status">Starting the Setu service…</p>}
      {!starting && waiting && <p role="status">Waiting for your browser…</p>}
      {!starting && !waiting && message !== null && <p role="status">{message}</p>}
      {signedIn !== null && <p>Signed in as {signedIn}</p>}
    </section>
  );
}
