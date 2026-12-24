import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";

import type { SignOutOutcome } from "./corporatePort";
import { SignOut } from "./SignOut";

function outcomeOf(outcome: SignOutOutcome) {
  return vi.fn(() => Promise.resolve(outcome));
}

describe("SignOut", () => {
  it("names the sessions it ends and signs out only after confirmation", async () => {
    const onSignOut = outcomeOf({ outcome: "signed_out" });
    render(<SignOut signedIn liveDeviceIds={["pixel-7"]} onSignOut={onSignOut} />);

    fireEvent.click(screen.getByRole("button", { name: "Sign out" }));
    expect(screen.getByRole("alertdialog")).toHaveTextContent("1 live session will end:");
    expect(screen.getByText("pixel-7")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Cancel" })).toHaveFocus();
    fireEvent.keyDown(window, { key: "Escape" });
    expect(screen.queryByRole("alertdialog")).toBeNull();
    expect(onSignOut).not.toHaveBeenCalled();

    fireEvent.click(screen.getByRole("button", { name: "Sign out" }));
    fireEvent.click(screen.getByRole("button", { name: "End sessions and sign out" }));
    expect(onSignOut).toHaveBeenCalledTimes(1);
    await waitFor(() => {
      expect(screen.getByRole("button", { name: "Sign out" })).toBeEnabled();
    });
  });

  it("keeps the attached-service warning after the button is gone", async () => {
    const onSignOut = outcomeOf({ outcome: "signed_out_not_owned" });
    const { rerender } = render(<SignOut signedIn liveDeviceIds={[]} onSignOut={onSignOut} />);
    fireEvent.click(screen.getByRole("button", { name: "Sign out" }));
    rerender(<SignOut signedIn={false} liveDeviceIds={[]} onSignOut={onSignOut} />);
    expect(await screen.findByRole("alert")).toHaveTextContent(
      "that service keeps your sign-in until it stops",
    );
    expect(screen.queryByRole("button", { name: "Sign out" })).toBeNull();
  });

  it.each<[() => Promise<SignOutOutcome>, string]>([
    [outcomeOf({ outcome: "in_progress" }), "Finish or cancel the browser sign-in first."],
    [outcomeOf({ outcome: "failed" }), "Couldn't sign out. Try again."],
    [() => Promise.reject(new Error("bridge")), "Couldn't sign out. Try again."],
  ])("explains a refused sign-out", async (onSignOut, copy) => {
    render(<SignOut signedIn liveDeviceIds={[]} onSignOut={onSignOut} />);
    fireEvent.click(screen.getByRole("button", { name: "Sign out" }));
    expect(await screen.findByRole("alert")).toHaveTextContent(copy);
  });

  it("closes the question when the sign-in goes away, and doesn't bring it back", () => {
    const onSignOut = vi.fn(() => Promise.resolve<SignOutOutcome>({ outcome: "signed_out" }));
    const at = (signedIn: boolean) => (
      <SignOut signedIn={signedIn} liveDeviceIds={["dev-1"]} onSignOut={onSignOut} />
    );
    const { rerender } = render(at(true));
    fireEvent.click(screen.getByRole("button", { name: "Sign out" }));
    expect(screen.getByRole("alertdialog")).toBeInTheDocument();

    rerender(at(false));
    expect(screen.queryByRole("alertdialog")).toBeNull();
    rerender(at(true));
    expect(screen.queryByRole("alertdialog")).toBeNull();
    expect(onSignOut).not.toHaveBeenCalled();
  });
});
