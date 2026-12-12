import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";

import type { ConnectOutcome } from "../pair/pairPort";
import type { DevicesPort, ForgetOutcome, ListOutcome, NicknameOutcome } from "./devicesPort";
import type { PresenceOutcome, PresencePort, PresenceRow } from "./presencePort";
import type { Clock } from "../../state/clock";
import { CorporateDirectory } from "./CorporateDirectory";

const online: PresenceRow = {
  device_id: "dev-A",
  online: true,
  sessions: 2,
  nickname: "Lab phone",
};

function listed(devices: PresenceRow[]): PresenceOutcome {
  return { outcome: "listed", devices };
}

function fakePresence(outcomes: PresenceOutcome[]) {
  const last = outcomes[outcomes.length - 1];
  if (last === undefined) {
    throw new Error("fakePresence needs at least one outcome");
  }
  let index = 0;
  const presence = vi.fn((): Promise<PresenceOutcome> => {
    const outcome = outcomes[Math.min(index, outcomes.length - 1)] ?? last;
    index += 1;
    return Promise.resolve(outcome);
  });
  const port: PresencePort = { presence };
  return { port, presence };
}

function fakeDevicesPort(): DevicesPort {
  return {
    list: vi.fn((): Promise<ListOutcome> => Promise.resolve({ outcome: "listed", devices: [] })),
    forget: vi.fn((): Promise<ForgetOutcome> => Promise.resolve({ outcome: "forgotten" })),
    setNickname: vi.fn((): Promise<NicknameOutcome> =>
      Promise.resolve({ outcome: "saved", nickname: null }),
    ),
    connect: vi.fn((): Promise<ConnectOutcome> => Promise.resolve({ outcome: "not_ready" })),
    cancelConnect: vi.fn(() => Promise.resolve(true)),
  };
}

const clock: Clock = { now: () => 1_000 };

function renderDirectory(port: PresencePort, devicesPort: DevicesPort = fakeDevicesPort()) {
  return render(
    <CorporateDirectory
      presencePort={port}
      devicesPort={devicesPort}
      clock={clock}
      epoch={1}
      liveDeviceIds={[]}
    />,
  );
}

describe("CorporateDirectory", () => {
  it("shows the availability, nickname and open-session suffix", async () => {
    const { port } = fakePresence([listed([online])]);
    renderDirectory(port);
    expect(
      await screen.findByRole("button", { name: "Lab phone · dev-A · Online · 2 sessions open" }),
    ).toBeInTheDocument();

    const one: PresenceRow = { ...online, sessions: 1 };
    const second = fakePresence([listed([one])]);
    renderDirectory(second.port);
    expect(
      await screen.findByRole("button", { name: "Lab phone · dev-A · Online · 1 session open" }),
    ).toBeInTheDocument();
  });

  it("shows Offline without a session suffix", async () => {
    const offline: PresenceRow = {
      device_id: "dev-B",
      online: false,
      sessions: 3,
      nickname: null,
    };
    const { port } = fakePresence([listed([offline])]);
    renderDirectory(port);
    expect(await screen.findByRole("button", { name: "dev-B · Offline" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "dev-B · Offline" }).textContent).not.toContain(
      "session",
    );
  });

  it("shows Last seen unknown once a later poll fails", async () => {
    const { port, presence } = fakePresence([listed([online]), { outcome: "failed", code: null }]);
    renderDirectory(port);
    await screen.findByRole("button", { name: "Lab phone · dev-A · Online · 2 sessions open" });

    act(() => {
      window.dispatchEvent(new Event("focus"));
    });
    expect(
      await screen.findByRole("button", { name: "Lab phone · dev-A · Last seen unknown" }),
    ).toBeInTheDocument();
    expect(presence).toHaveBeenCalledTimes(2);
  });

  it("shows the empty-grant copy for an empty snapshot", async () => {
    const { port } = fakePresence([listed([])]);
    renderDirectory(port);
    expect(
      await screen.findByText("Your organization hasn't granted you any devices."),
    ).toBeInTheDocument();
  });

  it.each([
    [{ outcome: "not_ready" }, "The Setu service isn't ready yet. Try again in a moment."],
    [{ outcome: "sign_in_needed" }, "Sign in with your organization to see your devices."],
    [{ outcome: "revoked" }, "Your access was revoked. Contact your administrator."],
    [
      { outcome: "timed_out" },
      "Couldn't reach your organization's relay. Availability is unknown.",
    ],
    [
      { outcome: "failed", code: 7 },
      "Couldn't reach your organization's relay. Availability is unknown. (error 7)",
    ],
    [
      { outcome: "failed", code: null },
      "Couldn't reach your organization's relay. Availability is unknown.",
    ],
  ] as const)("shows the message for %j and refreshes", async (outcome, message) => {
    const { port, presence } = fakePresence([outcome, listed([online])]);
    renderDirectory(port);
    expect(await screen.findByRole("alert")).toHaveTextContent(message);

    fireEvent.click(screen.getByRole("button", { name: "Refresh" }));
    expect(
      await screen.findByRole("button", { name: /Lab phone · dev-A · Online/ }),
    ).toBeInTheDocument();
    expect(presence).toHaveBeenCalledTimes(2);
  });

  it("opens a corporate detail with nickname and Connect but no Forget", async () => {
    const { port } = fakePresence([listed([online])]);
    const connect = vi.fn((): Promise<ConnectOutcome> => Promise.resolve({ outcome: "not_ready" }));
    const devicesPort: DevicesPort = { ...fakeDevicesPort(), connect };
    renderDirectory(port, devicesPort);

    fireEvent.click(
      await screen.findByRole("button", { name: "Lab phone · dev-A · Online · 2 sessions open" }),
    );
    expect(screen.getByRole("heading", { level: 3, name: "dev-A" })).toBeInTheDocument();
    expect(screen.getByLabelText("Nickname")).toHaveValue("Lab phone");
    expect(screen.getByRole("button", { name: "Connect" })).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Forget device" })).toBeNull();

    fireEvent.click(screen.getByRole("button", { name: "Connect" }));
    await waitFor(() => {
      expect(connect).toHaveBeenCalledWith("dev-A");
    });
  });

  it("never renders the wire-only transport or connected_at fields", async () => {
    const wire = {
      device_id: "dev-A",
      online: true,
      sessions: 0,
      nickname: null,
      transport: "tcp",
      connected_at: "2026-12-12T05:42:11.475115573Z",
    };
    const row: PresenceRow = wire;
    const { port } = fakePresence([listed([row])]);
    renderDirectory(port);
    await screen.findByRole("button", { name: "dev-A · Online" });

    expect(document.body.textContent).not.toContain("tcp");
    expect(document.body.textContent).not.toContain("wss");
    expect(document.body.textContent).not.toContain("2026-12-12T05:42:11.475115573Z");
  });
});
