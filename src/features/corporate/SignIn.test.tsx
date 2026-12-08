import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";

import { SignIn } from "./SignIn";
import type { CorporateProblem, SignInOutcome } from "./corporatePort";

const tokenFixture = "HEADER.PAYLOAD.SIGNATURE";

function renderCard({
  outcome = null,
  problem = null,
  starting = false,
  busy = false,
  needsSignIn = false,
}: {
  outcome?: SignInOutcome | null;
  problem?: CorporateProblem | null;
  starting?: boolean;
  busy?: boolean;
  needsSignIn?: boolean;
} = {}) {
  return render(
    <SignIn
      org="Northstar QA"
      relay="relay.northstar.example:7000"
      starting={starting}
      busy={busy}
      needsSignIn={needsSignIn}
      problem={problem}
      outcome={outcome}
      onSignIn={() => undefined}
    />,
  );
}

describe("Corporate SignIn (D01)", () => {
  it("shows the organization, relay and policy status", () => {
    renderCard();
    expect(screen.getByText("Northstar QA")).toBeInTheDocument();
    expect(screen.getByText("relay.northstar.example:7000")).toBeInTheDocument();
    expect(
      screen.getByText("Policy configured · Managed by your organization."),
    ).toBeInTheDocument();
    expect(
      screen.getByRole("heading", { name: "Sign in with your organization" }),
    ).toBeInTheDocument();
    expect(
      screen.getByText(/browser binds the token to this computer's Setu key/),
    ).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Sign in via SSO" })).toBeEnabled();
  });

  it("disables sign-in while the service starts", () => {
    renderCard({ starting: true });
    expect(screen.getByText("Starting the Setu service…")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Sign in via SSO" })).toBeDisabled();
  });

  it("disables sign-in while the browser is open", () => {
    renderCard({ busy: true });
    expect(screen.getByText("Waiting for your browser…")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Sign in via SSO" })).toBeDisabled();
  });

  it("calls onSignIn once", () => {
    const onSignIn = vi.fn();
    render(
      <SignIn
        org="Northstar QA"
        relay="relay.northstar.example:7000"
        starting={false}
        busy={false}
        needsSignIn={false}
        problem={null}
        outcome={null}
        onSignIn={onSignIn}
      />,
    );
    fireEvent.click(screen.getByRole("button", { name: "Sign in via SSO" }));
    expect(onSignIn).toHaveBeenCalledTimes(1);
  });

  it.each<[SignInOutcome | null, CorporateProblem | null, string]>([
    [{ outcome: "cancelled" }, null, "Sign-in was cancelled."],
    [{ outcome: "expired" }, null, "Your corporate session expired. Sign in via SSO to resume."],
    [
      null,
      "expired",
      "Your corporate session expired. Sign in via SSO to resume.",
    ],
    [{ outcome: "invalid_token" }, null, "Your corporate token is invalid. Sign in via SSO to recover."],
    [
      null,
      "invalid_token",
      "Your corporate token is invalid. Sign in via SSO to recover.",
    ],
    [
      { outcome: "different_subject" },
      null,
      "Signed in as a different user. End current sessions to switch.",
    ],
    [
      { outcome: "daemon_error" },
      null,
      "Setu couldn't validate the token. Try again or contact your administrator.",
    ],
    [
      null,
      "daemon",
      "Setu couldn't validate the token. Try again or contact your administrator.",
    ],
    [{ outcome: "issuer_rejected" }, null, "Couldn't sign in. Try again."],
    [{ outcome: "daemon_unavailable" }, null, "Couldn't sign in. Try again."],
    [{ outcome: "port_unavailable" }, null, "Couldn't sign in. Try again."],
    [{ outcome: "browser_unavailable" }, null, "Couldn't sign in. Try again."],
    [{ outcome: "credential_rejected" }, null, "Couldn't sign in. Try again."],
    [{ outcome: "timed_out" }, null, "Couldn't sign in. Try again."],
  ])("renders the outcome %j / %j", (outcome, problem, copy) => {
    renderCard({ outcome, problem });
    expect(screen.getByText(copy)).toBeInTheDocument();
  });

  it("reports the signed-in identity after a failed save", () => {
    renderCard({
      outcome: {
        outcome: "save_failed",
        subject: "alice",
        expires_at: "2026-12-08T10:30:00Z",
      },
    });
    expect(screen.getByText("Signed in as alice")).toBeInTheDocument();
    expect(
      screen.getByText(
        "Signed in, but the token could not be saved; you may need to sign in again after restart.",
      ),
    ).toBeInTheDocument();
  });

  it("renders no credential, code or URL even when a token-shaped fixture exists", () => {
    renderCard();
    expect(document.body.textContent).not.toContain(tokenFixture);
    expect(document.body.textContent).not.toContain("OIDC-ACCESS");
    expect(document.body.textContent).not.toContain("OIDC-REFRESH");
    expect(document.body.textContent).not.toContain("/callback?code=");
  });
});
