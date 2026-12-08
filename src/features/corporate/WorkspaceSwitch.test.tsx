import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";

import { WorkspaceSwitch } from "./WorkspaceSwitch";
import type { SwitchOutcome } from "./corporatePort";

function renderDialog({
  current = "solo" as const,
  configured = true,
  busy = false,
  outcome = null as SwitchOutcome | null,
  onSelect = vi.fn(),
  onClose = vi.fn(),
} = {}) {
  render(
    <WorkspaceSwitch
      current={current}
      configured={configured}
      org="Northstar QA"
      busy={busy}
      outcome={outcome}
      onSelect={onSelect}
      onClose={onClose}
    />,
  );
  return { onSelect, onClose };
}

describe("WorkspaceSwitch (D01)", () => {
  it("offers Solo and Corporate and selects a workspace", () => {
    const { onSelect } = renderDialog();
    expect(screen.getByRole("dialog")).toHaveAttribute("aria-modal", "true");
    fireEvent.click(screen.getByRole("button", { name: /Corporate/ }));
    expect(onSelect).toHaveBeenCalledWith("corporate");
  });

  it("disables Corporate without a valid profile", () => {
    renderDialog({ configured: false });
    const corporate = screen.getByRole("button", { name: /Corporate/ });
    expect(corporate).toBeDisabled();
    expect(
      screen.getByText("Ask your IT administrator for a corporate profile."),
    ).toBeInTheDocument();
  });

  it("names the reason a switch is refused", () => {
    renderDialog({ outcome: { outcome: "live_sessions", count: 2 } });
    expect(
      screen.getByText("End your live sessions before switching workspaces."),
    ).toBeInTheDocument();
  });

  it("names a pending request", () => {
    renderDialog({ outcome: { outcome: "pending_connect" } });
    expect(
      screen.getByText("Cancel the pending request before switching workspaces."),
    ).toBeInTheDocument();
  });

  it("shows the restart copy and disables both choices", () => {
    renderDialog({ outcome: { outcome: "restarting", attached: false } });
    expect(screen.getByText("Restarting Setu…")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: /Solo/ })).toBeDisabled();
    expect(screen.getByRole("button", { name: /Corporate/ })).toBeDisabled();
  });

  it("disables both choices while working and closes on Cancel", () => {
    const { onClose } = renderDialog({ busy: true });
    expect(screen.getByRole("button", { name: /Solo/ })).toBeDisabled();
    fireEvent.click(screen.getByRole("button", { name: "Cancel" }));
    expect(onClose).toHaveBeenCalledTimes(1);
  });
});
