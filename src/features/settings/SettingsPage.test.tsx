import { act, fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";

import type { ApplyOutcome, SettingsPort, SettingsView } from "./settingsPort";
import { SettingsPage } from "./SettingsPage";

const view: SettingsView = {
  label: "Desk",
  relay: "wss://relay.example.test",
  relay_pin: "",
  proxy: "",
  relay_ca: "",
  audit: false,
  default_label: "machine",
  default_relay: "wss://fallback.example.test",
};

function fakePort(
  get: SettingsPort["get"],
  apply: SettingsPort["apply"] = vi.fn(() => Promise.resolve<ApplyOutcome>({ outcome: "applied" })),
): SettingsPort {
  return { get, apply, pickRelayCa: vi.fn(), applyLabel: vi.fn() };
}

function deferred<T>(): { promise: Promise<T>; resolve(value: T): void } {
  let resolve: (value: T) => void = () => undefined;
  const promise = new Promise<T>((done) => {
    resolve = done;
  });
  return {
    promise,
    resolve: (value) => {
      resolve(value);
    },
  };
}

function loaded(port: SettingsPort, liveDeviceIds: string[] = []) {
  return render(<SettingsPage port={port} liveDeviceIds={liveDeviceIds} />);
}

describe("SettingsPage", () => {
  it("loads the form and uses the defaults as placeholders", async () => {
    loaded(fakePort(() => Promise.resolve(view)));
    expect(screen.getByRole("status")).toHaveTextContent("Loading settings…");

    expect(await screen.findByDisplayValue("Desk")).toBeInTheDocument();
    expect(screen.getByDisplayValue("wss://relay.example.test")).toBeInTheDocument();
    expect(screen.getByLabelText("Computer name")).toHaveAttribute("placeholder", "machine");
    expect(screen.getByLabelText("Custom relay URL")).toHaveAttribute(
      "placeholder",
      "wss://fallback.example.test",
    );
    expect(screen.getByLabelText("Corporate HTTP proxy")).toHaveAttribute(
      "placeholder",
      "http://proxy.example.test:8080",
    );
    expect(screen.getByText(/Leave empty to use the built-in relay/)).toBeInTheDocument();
  });

  it("applies without a dialog when no sessions are live", async () => {
    const apply = vi.fn(() => Promise.resolve<ApplyOutcome>({ outcome: "applied" }));
    loaded(fakePort(() => Promise.resolve(view), apply));
    await screen.findByDisplayValue("Desk");

    fireEvent.change(screen.getByLabelText("Computer name"), {
      target: { value: "  New desk  " },
    });
    fireEvent.click(screen.getByRole("button", { name: "Apply and restart" }));

    expect(apply).toHaveBeenCalledTimes(1);
    expect(apply).toHaveBeenCalledWith({
      label: "  New desk  ",
      relay: "wss://relay.example.test",
      relay_pin: "",
      proxy: "",
      relay_ca: "",
      audit: false,
    });
    expect(await screen.findByRole("status")).toHaveTextContent(
      "Settings applied. The Setu service is restarting.",
    );
  });

  it("lists live sessions in the confirm and applies only after confirmation", async () => {
    const apply = vi.fn(() => Promise.resolve<ApplyOutcome>({ outcome: "applied" }));
    loaded(
      fakePort(() => Promise.resolve(view), apply),
      ["pixel-7", "tablet-9"],
    );
    await screen.findByDisplayValue("Desk");

    fireEvent.click(screen.getByRole("button", { name: "Apply and restart" }));
    expect(screen.getByRole("alertdialog")).toHaveTextContent("2 live sessions will end:");
    expect(screen.getByText("pixel-7")).toBeInTheDocument();
    expect(screen.getByText("tablet-9")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Cancel" })).toHaveFocus();

    fireEvent.click(screen.getByRole("button", { name: "Cancel" }));
    expect(apply).not.toHaveBeenCalled();
    expect(screen.queryByRole("alertdialog")).toBeNull();

    fireEvent.click(screen.getByRole("button", { name: "Apply and restart" }));
    fireEvent.click(screen.getByRole("button", { name: "Restart and apply" }));
    expect(apply).toHaveBeenCalledTimes(1);
  });

  it("marks, focuses and explains only the invalid field", async () => {
    const apply = vi.fn(() =>
      Promise.resolve<ApplyOutcome>({
        outcome: "invalid",
        field: "relay_pin",
        problem: "needs_wss",
      }),
    );
    loaded(fakePort(() => Promise.resolve(view), apply));
    await screen.findByDisplayValue("Desk");

    fireEvent.click(screen.getByRole("button", { name: "Apply and restart" }));

    expect(await screen.findByRole("alert")).toHaveTextContent(
      "A certificate pin needs a wss:// relay.",
    );
    const pin = screen.getByLabelText("Relay certificate pin");
    expect(pin).toHaveAttribute("aria-invalid", "true");
    expect(pin).toHaveFocus();
    expect(screen.getByLabelText("Computer name")).not.toHaveAttribute("aria-invalid");
    expect(pin.getAttribute("aria-describedby")).toContain("setting-error");
  });

  it.each<[ApplyOutcome, string]>([
    [{ outcome: "relaunching" }, "Settings saved. Restarting Setu…"],
    [{ outcome: "saved_for_next_start" }, "Settings saved. They apply the next time Setu starts."],
    [
      { outcome: "saved_not_owned" },
      "Settings saved. Setu is using a service it can't restart, so restart this computer to apply them.",
    ],
  ])("shows the outcome text for %j", async (outcome, copy) => {
    loaded(
      fakePort(
        () => Promise.resolve(view),
        () => Promise.resolve(outcome),
      ),
    );
    await screen.findByDisplayValue("Desk");
    fireEvent.click(screen.getByRole("button", { name: "Apply and restart" }));
    expect(await screen.findByRole("status")).toHaveTextContent(copy);
  });

  it("shows save_failed as an alert", async () => {
    loaded(
      fakePort(
        () => Promise.resolve(view),
        () => Promise.resolve({ outcome: "save_failed" }),
      ),
    );
    await screen.findByDisplayValue("Desk");
    fireEvent.click(screen.getByRole("button", { name: "Apply and restart" }));
    expect(await screen.findByRole("alert")).toHaveTextContent(
      "Couldn't save settings. Try again.",
    );
  });

  it("retries a rejected get and shows a rejected apply as an alert", async () => {
    const get = vi
      .fn<SettingsPort["get"]>()
      .mockRejectedValueOnce(new Error("ipc"))
      .mockResolvedValueOnce(view);
    const apply = vi.fn(() => Promise.reject(new Error("ipc")));
    loaded(fakePort(get, apply));

    expect(await screen.findByRole("alert")).toHaveTextContent(
      "Couldn't reach the Setu service. Try again.",
    );
    fireEvent.click(screen.getByRole("button", { name: "Try again" }));
    expect(await screen.findByDisplayValue("Desk")).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "Apply and restart" }));
    expect(await screen.findByRole("alert")).toHaveTextContent(
      "Couldn't reach the Setu service. Try again.",
    );
  });

  it("ignores a late load after unmount", async () => {
    const pending = deferred<SettingsView>();
    const { unmount } = loaded(fakePort(() => pending.promise));
    unmount();
    await act(async () => {
      pending.resolve(view);
      await pending.promise;
    });
    expect(screen.queryByDisplayValue("Desk")).toBeNull();
  });

  it("fills the CA path from the picker, and applies it with the audit choice", async () => {
    const apply = vi.fn(() => Promise.resolve<ApplyOutcome>({ outcome: "applied" }));
    const pickRelayCa = vi
      .fn<SettingsPort["pickRelayCa"]>()
      .mockResolvedValueOnce("/etc/relay-ca.pem")
      .mockResolvedValueOnce(null);
    loaded({ ...fakePort(() => Promise.resolve(view), apply), pickRelayCa });
    await screen.findByDisplayValue("Desk");

    const audit = screen.getByRole("checkbox", { name: "Keep an audit log on this computer" });
    expect(audit).not.toBeChecked();
    fireEvent.click(audit);
    fireEvent.click(screen.getByRole("button", { name: "Browse…" }));
    expect(await screen.findByDisplayValue("/etc/relay-ca.pem")).toBeInTheDocument();
    await act(async () => {
      fireEvent.click(screen.getByRole("button", { name: "Browse…" }));
      await Promise.resolve();
    });
    expect(screen.getByLabelText("Relay CA certificate")).toHaveValue("/etc/relay-ca.pem");

    fireEvent.click(screen.getByRole("button", { name: "Apply and restart" }));
    expect(apply).toHaveBeenCalledWith(
      expect.objectContaining({ relay_ca: "/etc/relay-ca.pem", audit: true }),
    );
    expect(await screen.findByText(/Settings applied/)).toBeInTheDocument();
  });

  it.each<[ApplyOutcome, string]>([
    [
      { outcome: "invalid", field: "relay_ca", problem: "unreadable" },
      "Couldn't read that file. Enter the full path of a certificate file on this computer.",
    ],
    [
      { outcome: "invalid", field: "relay_ca", problem: "format" },
      "That file has no PEM certificate. Ask your administrator for the CA in PEM format.",
    ],
  ])("explains a refused CA file and focuses the field", async (outcome, copy) => {
    loaded(
      fakePort(
        () => Promise.resolve(view),
        () => Promise.resolve(outcome),
      ),
    );
    await screen.findByDisplayValue("Desk");
    fireEvent.click(screen.getByRole("button", { name: "Apply and restart" }));
    expect(await screen.findByRole("alert")).toHaveTextContent(copy);
    expect(screen.getByLabelText("Relay CA certificate")).toHaveFocus();
  });
});
