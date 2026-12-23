import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";

import { RecoveryPanel } from "./RecoveryPanel";

describe("RecoveryPanel", () => {
  it("shows the message as one alert without a button for admin-only recovery", () => {
    render(
      <RecoveryPanel
        recovery={{
          message: "Your organization doesn't grant you this device. Contact your administrator.",
          action: null,
        }}
      />,
    );
    expect(screen.getByRole("alert")).toHaveTextContent(
      "Your organization doesn't grant you this device. Contact your administrator.",
    );
    expect(screen.queryByRole("button")).toBeNull();
  });

  it("offers SSO for a sign-in recovery and calls the handler once per click", () => {
    const onSignIn = vi.fn();
    render(
      <RecoveryPanel
        recovery={{
          message: "Sign in with your organization to connect.",
          action: "sign_in",
        }}
        onSignIn={onSignIn}
      />,
    );
    expect(onSignIn).not.toHaveBeenCalled();
    const button = screen.getByRole("button", { name: "Sign in via SSO" });
    fireEvent.click(button);
    fireEvent.click(button);
    expect(onSignIn).toHaveBeenCalledTimes(2);
  });

  it("hides the SSO button without a handler", () => {
    render(
      <RecoveryPanel
        recovery={{
          message: "Your corporate session expired. Sign in via SSO to resume.",
          action: "sign_in",
        }}
      />,
    );
    expect(screen.getByRole("alert")).toHaveTextContent(
      "Your corporate session expired. Sign in via SSO to resume.",
    );
    expect(screen.queryByRole("button", { name: "Sign in via SSO" })).toBeNull();
  });
});
