import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import type { DaemonPort } from "../daemon/status";
import type { CorporateSignedIn, SignInOutcome } from "../features/corporate/corporatePort";
import type { SessionPort } from "../features/session/sessionPort";
import { systemClock } from "../state/clock";
import { WorkspacePage } from "./WorkspacePage";

const daemonPort: DaemonPort = {
  current: () => Promise.resolve({ state: "stopped" }),
  subscribe: () => Promise.resolve(() => undefined),
};
const sessionPort: SessionPort = {
  stop: () => Promise.resolve({ outcome: "no_session" }),
};

const signedIn: CorporateSignedIn = {
  subject: "alice",
  expires_at: "2026-12-08T10:30:00Z",
};

function renderPage({
  needsSignIn = false,
  outcome = null,
}: {
  needsSignIn?: boolean;
  outcome?: SignInOutcome | null;
} = {}) {
  render(
    <WorkspacePage
      port={daemonPort}
      sessions={[]}
      adb={null}
      clock={systemClock}
      adbPort={null}
      sessionPort={sessionPort}
      clipboard={{ writeText: () => Promise.resolve() }}
      pairing={false}
      onPair={() => undefined}
      onPairingClose={() => undefined}
      pairDraft=""
      onPairDraftChange={() => undefined}
      ended={[]}
      onDismissEnded={() => undefined}
      mode="corporate"
      org="Northstar QA"
      relay="relay.northstar.example:7000"
      signedIn={signedIn}
      needsSignIn={needsSignIn}
      signInOutcome={outcome}
      onSignIn={() => undefined}
    />,
  );
}

describe("WorkspacePage corporate signed-in notices (P12)", () => {
  it("shows the save-failed warning without dropping the signed-in subject", () => {
    renderPage({
      outcome: {
        outcome: "save_failed",
        subject: "alice",
        expires_at: "2026-12-08T10:30:00Z",
      },
    });
    expect(screen.getByText(/Signed in as alice/)).toBeInTheDocument();
    expect(
      screen.getByText(
        "Signed in, but the token could not be saved; you may need to sign in again after restart.",
      ),
    ).toBeInTheDocument();
    expect(screen.queryByRole("heading", { name: "Sign in with your organization" })).toBeNull();
  });

  it("keeps the subject and shows the expired copy", () => {
    renderPage({ needsSignIn: true, outcome: { outcome: "expired" } });
    expect(screen.getByText(/Signed in as alice/)).toBeInTheDocument();
    expect(
      screen.getByText("Your corporate session expired. Sign in via SSO to resume."),
    ).toBeInTheDocument();
  });

  it("keeps the subject and shows the invalid-token copy", () => {
    renderPage({ needsSignIn: true, outcome: { outcome: "invalid_token" } });
    expect(screen.getByText(/Signed in as alice/)).toBeInTheDocument();
    expect(
      screen.getByText("Your corporate token is invalid. Sign in via SSO to recover."),
    ).toBeInTheDocument();
  });

  it("keeps the subject and shows the different-subject copy", () => {
    renderPage({ needsSignIn: true, outcome: { outcome: "different_subject" } });
    expect(screen.getByText(/Signed in as alice/)).toBeInTheDocument();
    expect(
      screen.getByText("Signed in as a different user. End current sessions to switch."),
    ).toBeInTheDocument();
  });
});
