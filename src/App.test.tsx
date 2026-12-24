import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import { App } from "./App";
import type { WindowPort } from "./app/windowLifecycle";
import type { DaemonPort, DaemonStatus } from "./daemon/status";
import type {
  DevicesPort,
  ForgetOutcome,
  ListOutcome,
  NicknameOutcome,
} from "./features/devices/devicesPort";
import type { PresenceOutcome, PresencePort } from "./features/devices/presencePort";
import type { AdbPort } from "./features/adb/adbStatus";
import type { DoctorOutcome, DiagnosticsPort } from "./features/diagnostics/diagnosticsPort";
import type { AuditOutcome, AuditPort } from "./features/audit/auditPort";
import type { ApplyOutcome, SettingsPort, SettingsView } from "./features/settings/settingsPort";
import type { ConnectOutcome, PairPort } from "./features/pair/pairPort";
import type { SessionPort } from "./features/session/sessionPort";
import type {
  CorporatePort,
  CorporateStatus,
  CorporateTokenEvent,
  SignInOutcome,
  SignOutOutcome,
  SwitchOutcome,
} from "./features/corporate/corporatePort";
import type { Clock } from "./state/clock";
import type { HubEvent, HubMessage } from "./state/sessionStore";
import type { SessionHubPort } from "./state/useSessions";

const daemonPort: DaemonPort = {
  current(): Promise<DaemonStatus> {
    return Promise.resolve({ state: "starting" });
  },
  subscribe() {
    return Promise.resolve(() => undefined);
  },
};

const hubPort: SessionHubPort = {
  subscribe() {
    return Promise.resolve(() => undefined);
  },
  resync() {
    return Promise.resolve();
  },
};

const pairPort: PairPort = {
  connect: vi.fn((): Promise<ConnectOutcome> => Promise.resolve({ outcome: "malformed" })),
  cancel: vi.fn(() => Promise.resolve(false)),
};

function fakeDevicesPort(): DevicesPort {
  return {
    list: vi.fn((): Promise<ListOutcome> => Promise.resolve({ outcome: "listed", devices: [] })),
    forget: vi.fn((): Promise<ForgetOutcome> => Promise.resolve({ outcome: "forgotten" })),
    setNickname: vi.fn((): Promise<NicknameOutcome> =>
      Promise.resolve({ outcome: "saved", nickname: null }),
    ),
    connect: vi.fn((): Promise<ConnectOutcome> =>
      Promise.resolve({
        outcome: "connected",
        session_id: "s1",
        device_id: "pixel-7",
        adb_addr: "127.0.0.1:41377",
      }),
    ),
    cancelConnect: vi.fn(() => Promise.resolve(true)),
  };
}

function fakePresencePort() {
  const presence = vi.fn((): Promise<PresenceOutcome> =>
    Promise.resolve({ outcome: "listed", devices: [] }),
  );
  const port: PresencePort = { presence };
  return { port, presence };
}

function fakeHub() {
  let push: (message: HubMessage) => void = () => undefined;
  const subscribe = vi.fn((onMessage: (message: HubMessage) => void) => {
    push = onMessage;
    return Promise.resolve(() => undefined);
  });
  const hub: SessionHubPort = {
    subscribe,
    resync() {
      return Promise.resolve();
    },
  };
  return {
    hub,
    subscribe,
    push: (message: HubMessage) => {
      push(message);
    },
  };
}

const liveSnapshot: HubMessage = {
  kind: "snapshot",
  epoch: 1,
  generation: 1,
  sessions: [
    {
      session_id: "s1",
      adb_addr: "127.0.0.1:41377",
      device_id: "pixel-7",
      started: "t0",
    },
  ],
};

describe("App", () => {
  it("opens the pairing dialog and closes it again", () => {
    render(<App port={daemonPort} hubPort={hubPort} pairPort={pairPort} />);
    fireEvent.click(screen.getByRole("button", { name: "Pair new device" }));
    expect(screen.getByRole("dialog")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Cancel" }));
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("keeps the live session line when ADB is down", async () => {
    let push: (message: HubMessage) => void = () => undefined;
    const hub: SessionHubPort = {
      subscribe(onMessage) {
        push = onMessage;
        return Promise.resolve(() => undefined);
      },
      resync() {
        return Promise.resolve();
      },
    };
    const adbPort: AdbPort = {
      current() {
        return Promise.resolve({ server: "down" });
      },
      subscribe() {
        return Promise.resolve(() => undefined);
      },
      connect() {
        return Promise.resolve({ outcome: "connected" });
      },
    };

    render(<App port={daemonPort} hubPort={hub} adbPort={adbPort} />);
    act(() => {
      push({
        kind: "snapshot",
        epoch: 1,
        generation: 1,
        sessions: [
          {
            session_id: "s1",
            adb_addr: "127.0.0.1:41377",
            device_id: "pixel-7",
            started: "t0",
          },
        ],
      });
    });

    expect(await screen.findByText("1 live session")).toBeInTheDocument();
    expect(
      await screen.findByText("127.0.0.1:41377 · ADB server isn't running. Connect ADB starts it."),
    ).toBeInTheDocument();
  });

  it("renders one card per live session and drops it on session_down", async () => {
    let push: (message: HubMessage) => void = () => undefined;
    const hub: SessionHubPort = {
      subscribe(onMessage) {
        push = onMessage;
        return Promise.resolve(() => undefined);
      },
      resync() {
        return Promise.resolve();
      },
    };
    const adbPort: AdbPort = {
      current: () => Promise.resolve({ server: "down" }),
      subscribe: () => Promise.resolve(() => undefined),
      connect: () => Promise.resolve({ outcome: "connected" }),
    };
    const sessionPort: SessionPort = {
      stop: () => Promise.resolve({ outcome: "no_session" }),
    };

    render(
      <App
        port={daemonPort}
        hubPort={hub}
        adbPort={adbPort}
        sessionPort={sessionPort}
        clipboard={{ writeText: () => Promise.resolve() }}
      />,
    );

    act(() => {
      push({
        kind: "snapshot",
        epoch: 1,
        generation: 1,
        sessions: [
          {
            session_id: "s1",
            adb_addr: "127.0.0.1:41377",
            device_id: "pixel-7",
            started: "t0",
          },
        ],
      });
    });

    expect(await screen.findByRole("article")).toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "pixel-7" })).toBeInTheDocument();

    act(() => {
      push({
        kind: "event",
        epoch: 1,
        generation: 1,
        event: { type: "session_down", session: "s1", abnormal: false },
      });
    });
    await waitFor(() => {
      expect(screen.queryByRole("article")).toBeNull();
    });
  });
});

describe("App rejoin banner and denial (P14)", () => {
  afterEach(() => {
    vi.useRealTimers();
  });

  const endings: HubEvent[] = [
    {
      type: "peer_closed",
      session: "s1",
      device_id: "pixel-7",
      peer_reason: "ended_on_device",
    },
    {
      type: "session_expired",
      session: "s1",
      device_id: "pixel-7",
      reason: "max_session_seconds",
    },
    { type: "session_down", session: "s1", abnormal: true },
  ];

  it.each(endings)("a %j removes the card and the holding banner", (ending) => {
    vi.useFakeTimers();
    let now = 1000;
    const clock: Clock = { now: () => now };
    let push: (message: HubMessage) => void = () => undefined;
    const hub: SessionHubPort = {
      subscribe(onMessage) {
        push = onMessage;
        return Promise.resolve(() => undefined);
      },
      resync() {
        return Promise.resolve();
      },
    };
    const adbPort: AdbPort = {
      current: () => Promise.resolve({ server: "down" }),
      subscribe: () => Promise.resolve(() => undefined),
      connect: () => Promise.resolve({ outcome: "connected" }),
    };

    render(<App port={daemonPort} hubPort={hub} adbPort={adbPort} clock={clock} />);
    act(() => {
      push({
        kind: "snapshot",
        epoch: 1,
        generation: 1,
        sessions: [
          {
            session_id: "s1",
            adb_addr: "127.0.0.1:41377",
            device_id: "pixel-7",
            started: "t0",
          },
        ],
      });
    });
    act(() => {
      push({
        kind: "event",
        epoch: 1,
        generation: 1,
        event: {
          type: "path_down",
          session: "s1",
          tunnel_id: "4be1c0d2a9f37e11",
          reason: "keepalive_timeout",
          transport: "relay-wss",
        },
      });
    });
    act(() => {
      now += 15000;
      vi.advanceTimersByTime(15000);
    });
    expect(screen.getByText(/Phone connection interrupted/)).toBeInTheDocument();

    act(() => {
      push({ kind: "event", epoch: 1, generation: 1, event: ending });
    });
    expect(screen.queryByRole("article")).toBeNull();
    expect(screen.queryByText(/Phone connection interrupted/)).toBeNull();
  });
});

describe("App shell navigation", () => {
  it("opens on the Workspace page with no Devices item without a devices port", () => {
    render(<App port={daemonPort} hubPort={hubPort} />);

    expect(screen.getByRole("heading", { level: 1, name: "Workspace" })).toBeInTheDocument();
    expect(screen.getByText("This computer · Solo · Local-first")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Devices" })).toBeNull();
  });

  it("switches to Devices, focuses its heading and hides the session cards", async () => {
    const { hub, push } = fakeHub();
    render(<App port={daemonPort} hubPort={hub} devicesPort={fakeDevicesPort()} />);
    act(() => {
      push(liveSnapshot);
    });
    expect(await screen.findByRole("article")).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "Devices" }));

    expect(screen.getByRole("heading", { level: 1, name: "Devices" })).toHaveFocus();
    expect(screen.getByText("Paired phones on this computer")).toBeInTheDocument();
    expect(screen.queryByRole("article")).toBeNull();
    expect(await screen.findByRole("heading", { name: "Saved devices" })).toBeInTheDocument();
  });

  it("keeps a session live across both switches, including an event while on Devices", async () => {
    const { hub, push } = fakeHub();
    render(<App port={daemonPort} hubPort={hub} devicesPort={fakeDevicesPort()} />);
    act(() => {
      push(liveSnapshot);
    });
    expect(await screen.findByRole("article")).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "Devices" }));
    act(() => {
      push({
        kind: "event",
        epoch: 1,
        generation: 1,
        event: {
          type: "path_up",
          session: "s1",
          tunnel_id: "t1",
          transport: "relay-wss",
          outage_ms: 0,
        },
      });
    });
    fireEvent.click(screen.getByRole("button", { name: "Workspace" }));

    expect(await screen.findByRole("article")).toBeInTheDocument();
    expect(screen.getByText("Transport: Relay (WSS)")).toBeInTheDocument();
  });

  it("subscribes to the hub once across both switches", async () => {
    const { hub, subscribe } = fakeHub();
    render(<App port={daemonPort} hubPort={hub} devicesPort={fakeDevicesPort()} />);
    await waitFor(() => {
      expect(subscribe).toHaveBeenCalledTimes(1);
    });

    fireEvent.click(screen.getByRole("button", { name: "Devices" }));
    fireEvent.click(screen.getByRole("button", { name: "Workspace" }));

    expect(subscribe).toHaveBeenCalledTimes(1);
  });

  it("keeps the pairing dialog open after a round trip to Devices", () => {
    render(
      <App
        port={daemonPort}
        hubPort={hubPort}
        pairPort={pairPort}
        devicesPort={fakeDevicesPort()}
      />,
    );
    fireEvent.click(screen.getByRole("button", { name: "Pair new device" }));
    expect(screen.getByRole("dialog")).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "Devices" }));
    expect(screen.queryByRole("dialog")).toBeNull();

    fireEvent.click(screen.getByRole("button", { name: "Workspace" }));
    expect(screen.getByRole("dialog")).toBeInTheDocument();
  });
});

describe("App saved devices", () => {
  it("renders the Saved devices section only when a devices port is given", async () => {
    const devicesPort = fakeDevicesPort();

    const { rerender } = render(<App port={daemonPort} hubPort={hubPort} />);
    expect(screen.queryByRole("heading", { name: "Saved devices" })).toBeNull();
    expect(screen.queryByRole("button", { name: "Devices" })).toBeNull();

    rerender(<App port={daemonPort} hubPort={hubPort} devicesPort={devicesPort} />);
    fireEvent.click(screen.getByRole("button", { name: "Devices" }));
    expect(await screen.findByRole("heading", { name: "Saved devices" })).toBeInTheDocument();
  });

  const daemonIn = (status: DaemonStatus): DaemonPort => ({
    current: () => Promise.resolve(status),
    subscribe: () => Promise.resolve(() => undefined),
  });

  it("shows the saved devices on the Workspace page once the service is ready", async () => {
    render(
      <App
        port={daemonIn({ state: "ready", version: "1.1.0", attached: false, generation: 1 })}
        hubPort={hubPort}
        devicesPort={fakeDevicesPort()}
      />,
    );

    expect(await screen.findByRole("heading", { name: "Saved devices" })).toBeInTheDocument();
    expect(screen.getByRole("heading", { level: 1, name: "Workspace" })).toBeInTheDocument();
  });

  it("does not ask for the saved devices while the service is starting", async () => {
    const list = vi.fn(() => fakeDevicesPort().list());
    render(
      <App
        port={daemonIn({ state: "starting" })}
        hubPort={hubPort}
        devicesPort={{ ...fakeDevicesPort(), list }}
      />,
    );

    expect(await screen.findByText("Starting the Setu service…")).toBeInTheDocument();
    expect(screen.queryByRole("heading", { name: "Saved devices" })).toBeNull();
    expect(list).not.toHaveBeenCalled();
  });
});

describe("App end states and Reconnect (UK-03)", () => {
  const pushSnapshot = (
    push: (message: HubMessage) => void,
    deviceId = "dev-1",
    epoch = 1,
  ): void => {
    act(() => {
      push({
        kind: "snapshot",
        epoch,
        generation: 1,
        sessions: [
          {
            session_id: "s1",
            adb_addr: "127.0.0.1:41377",
            device_id: deviceId,
            started: "t0",
          },
        ],
      });
    });
  };

  const pushEvent = (push: (message: HubMessage) => void, event: HubEvent): void => {
    act(() => {
      push({ kind: "event", epoch: 1, generation: 1, event });
    });
  };

  const peerClosed = (peer_reason: string): HubEvent => ({
    type: "peer_closed",
    session: "s1",
    device_id: "dev-1",
    peer_reason,
  });

  const fakeReconnectPort = () => {
    const connect = vi.fn((): Promise<ConnectOutcome> =>
      Promise.resolve({
        outcome: "connected",
        session_id: "s1",
        device_id: "dev-1",
        adb_addr: "127.0.0.1:41377",
      }),
    );
    return { devicesPort: { ...fakeDevicesPort(), connect }, connect };
  };

  it("shows the peer_closed reason and never retries on its own", async () => {
    const { devicesPort, connect } = fakeReconnectPort();
    const { hub, push } = fakeHub();
    render(<App port={daemonPort} hubPort={hub} devicesPort={devicesPort} />);
    pushSnapshot(push);
    expect(await screen.findByRole("article")).toBeInTheDocument();

    pushEvent(push, peerClosed("User ended"));

    const alert = await screen.findByRole("alert");
    expect(alert).toHaveTextContent("The session was ended on the phone.");
    expect(alert).toHaveTextContent("Reason: User ended");
    expect(screen.queryByRole("article")).toBeNull();
    expect(connect).not.toHaveBeenCalled();
  });

  const endings: Array<[HubEvent, string]> = [
    [
      {
        type: "session_expired",
        session: "s1",
        device_id: "dev-1",
        reason: "max_session_seconds",
      },
      "The session time limit was reached.",
    ],
    [
      { type: "session_down", session: "s1", abnormal: true },
      "The connection to the phone ended unexpectedly.",
    ],
  ];

  it.each(endings)("shows a notice for %j", async (event, text) => {
    const { hub, push } = fakeHub();
    render(<App port={daemonPort} hubPort={hub} />);
    pushSnapshot(push);
    expect(await screen.findByRole("article")).toBeInTheDocument();

    pushEvent(push, event);

    expect(await screen.findByRole("alert")).toHaveTextContent(text);
  });

  it("shows nothing for a normal Disconnect", async () => {
    const { hub, push } = fakeHub();
    render(<App port={daemonPort} hubPort={hub} />);
    pushSnapshot(push);
    expect(await screen.findByRole("article")).toBeInTheDocument();

    pushEvent(push, { type: "session_down", session: "s1", abnormal: false });

    await waitFor(() => {
      expect(screen.queryByRole("article")).toBeNull();
    });
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("reconnects by device id and hides the notice once that device is live", async () => {
    const { devicesPort, connect } = fakeReconnectPort();
    const { hub, push } = fakeHub();
    render(<App port={daemonPort} hubPort={hub} devicesPort={devicesPort} />);
    pushSnapshot(push);
    expect(await screen.findByRole("article")).toBeInTheDocument();
    pushEvent(push, peerClosed("User ended"));

    fireEvent.click(await screen.findByRole("button", { name: "Reconnect" }));

    expect(connect).toHaveBeenCalledTimes(1);
    expect(connect).toHaveBeenCalledWith("dev-1");

    pushSnapshot(push, "dev-1", 2);
    await waitFor(() => {
      expect(screen.queryByRole("alert")).toBeNull();
    });
    expect(await screen.findByRole("article")).toBeInTheDocument();
  });

  it("does not bring an old phone-side end back after a later Disconnect (BF-06)", async () => {
    const { hub, push } = fakeHub();
    render(<App port={daemonPort} hubPort={hub} devicesPort={fakeDevicesPort()} />);
    pushSnapshot(push);
    pushEvent(push, peerClosed("ended_on_device"));
    expect(await screen.findByRole("alert")).toBeInTheDocument();

    pushEvent(push, {
      type: "session_up",
      session: "s2",
      addr: "127.0.0.1:41378",
      device_id: "dev-1",
    });
    expect(await screen.findByRole("article")).toBeInTheDocument();
    pushEvent(push, { type: "session_down", session: "s2", abnormal: false });

    await waitFor(() => {
      expect(screen.queryByRole("article")).toBeNull();
    });
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("a dismissal does not hide a later session that reuses the id (BF-06)", async () => {
    let now = 0;
    const clock = { now: () => now };
    const { hub, push } = fakeHub();
    render(<App port={daemonPort} hubPort={hub} clock={clock} />);
    pushSnapshot(push);
    pushEvent(push, peerClosed("User ended"));
    fireEvent.click(await screen.findByRole("button", { name: "Dismiss" }));
    expect(screen.queryByRole("alert")).toBeNull();

    // A restarted daemon counts sessions from s1 again.
    now = 1000;
    pushSnapshot(push);
    expect(await screen.findByRole("article")).toBeInTheDocument();
    pushEvent(push, peerClosed("Second end"));
    expect(await screen.findByRole("alert")).toHaveTextContent("Reason: Second end");
  });

  it("keeps a dismissed notice hidden after a Devices round trip", async () => {
    const { hub, push } = fakeHub();
    render(<App port={daemonPort} hubPort={hub} devicesPort={fakeDevicesPort()} />);
    pushSnapshot(push);
    expect(await screen.findByRole("article")).toBeInTheDocument();
    pushEvent(push, peerClosed("User ended"));

    fireEvent.click(await screen.findByRole("button", { name: "Dismiss" }));
    await waitFor(() => {
      expect(screen.queryByRole("alert")).toBeNull();
    });

    fireEvent.click(screen.getByRole("button", { name: "Devices" }));
    fireEvent.click(screen.getByRole("button", { name: "Workspace" }));

    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("shows a notice without Reconnect when there is no devices port", async () => {
    const { hub, push } = fakeHub();
    render(<App port={daemonPort} hubPort={hub} />);
    pushSnapshot(push);
    expect(await screen.findByRole("article")).toBeInTheDocument();

    pushEvent(push, peerClosed("User ended"));

    expect(await screen.findByRole("alert")).toHaveTextContent(
      "The session was ended on the phone.",
    );
    expect(screen.queryByRole("button", { name: "Reconnect" })).toBeNull();
    expect(screen.getByRole("button", { name: "Dismiss" })).toBeInTheDocument();
  });
});

describe("App tray and quit (DT-09)", () => {
  function fakeWindowPort() {
    let notify: () => void = () => undefined;
    const unsubscribe = vi.fn(() => undefined);
    const hide = vi.fn(() => Promise.resolve());
    const quit = vi.fn(() => Promise.resolve());
    const onQuitRequested = vi.fn((cb: () => void) => {
      notify = cb;
      return Promise.resolve(unsubscribe);
    });
    const port: WindowPort = { hide, quit, onQuitRequested };
    return {
      port,
      hide,
      quit,
      onQuitRequested,
      unsubscribe,
      fire: () => {
        notify();
      },
    };
  }

  async function subscribeTo(fixture: ReturnType<typeof fakeWindowPort>): Promise<void> {
    await waitFor(() => {
      expect(fixture.onQuitRequested).toHaveBeenCalledTimes(1);
    });
  }

  it("quits at once with no live sessions and shows no dialog", async () => {
    const window = fakeWindowPort();
    render(<App port={daemonPort} hubPort={hubPort} windowPort={window.port} />);
    await subscribeTo(window);

    act(() => {
      window.fire();
    });

    await waitFor(() => {
      expect(window.quit).toHaveBeenCalledTimes(1);
    });
    expect(screen.queryByRole("alertdialog")).toBeNull();
  });

  it("confirms with one live session, cancels, then quits", async () => {
    const window = fakeWindowPort();
    const { hub, push } = fakeHub();
    render(<App port={daemonPort} hubPort={hub} windowPort={window.port} />);
    await subscribeTo(window);
    act(() => {
      push(liveSnapshot);
    });
    expect(await screen.findByRole("article")).toBeInTheDocument();

    act(() => {
      window.fire();
    });
    expect(screen.getByRole("alertdialog")).toHaveTextContent("1 live session will end.");

    fireEvent.click(screen.getByRole("button", { name: "Cancel" }));
    expect(screen.queryByRole("alertdialog")).toBeNull();
    expect(window.quit).not.toHaveBeenCalled();

    act(() => {
      window.fire();
    });
    fireEvent.click(screen.getByRole("button", { name: "Quit" }));

    await waitFor(() => {
      expect(window.quit).toHaveBeenCalledTimes(1);
    });
  });

  it("shows the confirm on the Devices page too", async () => {
    const window = fakeWindowPort();
    const { hub, push } = fakeHub();
    render(
      <App
        port={daemonPort}
        hubPort={hub}
        devicesPort={fakeDevicesPort()}
        windowPort={window.port}
      />,
    );
    await subscribeTo(window);
    act(() => {
      push(liveSnapshot);
    });
    fireEvent.click(screen.getByRole("button", { name: "Devices" }));

    act(() => {
      window.fire();
    });

    expect(screen.getByRole("alertdialog")).toBeInTheDocument();
    expect(screen.getByRole("heading", { level: 1, name: "Devices" })).toBeInTheDocument();
  });

  it("moves to tray only with a window port", () => {
    const window = fakeWindowPort();
    const { rerender } = render(
      <App port={daemonPort} hubPort={hubPort} windowPort={window.port} />,
    );
    expect(screen.getByRole("button", { name: "Move to tray" })).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "Move to tray" }));
    expect(window.hide).toHaveBeenCalledTimes(1);

    rerender(<App port={daemonPort} hubPort={hubPort} />);
    expect(screen.queryByRole("button", { name: "Move to tray" })).toBeNull();
  });

  it("unsubscribes from quit-requested on unmount", async () => {
    const window = fakeWindowPort();
    const { unmount } = render(
      <App port={daemonPort} hubPort={hubPort} windowPort={window.port} />,
    );
    await subscribeTo(window);

    unmount();

    expect(window.unsubscribe).toHaveBeenCalledTimes(1);
  });
});

describe("App robustness (UK-04)", () => {
  it("keeps the pairing draft across a Devices round trip", () => {
    const { hub } = fakeHub();
    render(
      <App port={daemonPort} hubPort={hub} pairPort={pairPort} devicesPort={fakeDevicesPort()} />,
    );
    fireEvent.click(screen.getByRole("button", { name: "Pair new device" }));
    fireEvent.change(screen.getByLabelText("Pairing code"), {
      target: { value: "0012345678" },
    });

    fireEvent.click(screen.getByRole("button", { name: "Devices" }));
    fireEvent.click(screen.getByRole("button", { name: "Workspace" }));

    expect(screen.getByLabelText<HTMLInputElement>("Pairing code").value).toBe("0012-345678");
  });

  it("cancels a pending connect when the Workspace page is left", () => {
    const connect = vi.fn(() => new Promise<ConnectOutcome>(() => undefined));
    const cancel = vi.fn(() => Promise.resolve(true));
    const port: PairPort = { connect, cancel };
    const { hub } = fakeHub();
    render(<App port={daemonPort} hubPort={hub} pairPort={port} devicesPort={fakeDevicesPort()} />);
    fireEvent.click(screen.getByRole("button", { name: "Pair new device" }));
    fireEvent.change(screen.getByLabelText("Pairing code"), {
      target: { value: "0012345678" },
    });
    fireEvent.click(screen.getByRole("button", { name: "Connect" }));
    expect(screen.getByText("Connecting…")).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "Devices" }));

    expect(cancel).toHaveBeenCalledTimes(1);
  });

  it("clears the draft when the dialog closes", () => {
    render(<App port={daemonPort} hubPort={hubPort} pairPort={pairPort} />);
    fireEvent.click(screen.getByRole("button", { name: "Pair new device" }));
    fireEvent.change(screen.getByLabelText("Pairing code"), {
      target: { value: "0012345678" },
    });
    fireEvent.click(screen.getByRole("button", { name: "Cancel" }));
    expect(screen.queryByLabelText("Pairing code")).toBeNull();

    fireEvent.click(screen.getByRole("button", { name: "Pair new device" }));

    expect(screen.getByLabelText<HTMLInputElement>("Pairing code").value).toBe("");
  });

  it("a rejected quit shows the alert and a second request retries", async () => {
    let notify: () => void = () => undefined;
    const unsubscribe = vi.fn(() => undefined);
    const quit = vi.fn(() => Promise.reject(new Error("ipc")));
    const hide = vi.fn(() => Promise.resolve());
    const onQuitRequested = vi.fn((cb: () => void) => {
      notify = cb;
      return Promise.resolve(unsubscribe);
    });
    const port: WindowPort = { hide, quit, onQuitRequested };
    render(<App port={daemonPort} hubPort={hubPort} windowPort={port} />);
    await waitFor(() => {
      expect(onQuitRequested).toHaveBeenCalledTimes(1);
    });

    act(() => {
      notify();
    });
    expect(await screen.findByRole("alert")).toHaveTextContent("Couldn't quit Setu. Try again.");
    expect(quit).toHaveBeenCalledTimes(1);

    act(() => {
      notify();
    });
    await waitFor(() => {
      expect(quit).toHaveBeenCalledTimes(2);
    });
  });
});

describe("App pair-adb flag (DT-10)", () => {
  it("shows no Pair debugger without a pairAdbPort", async () => {
    const { hub, push } = fakeHub();
    render(<App port={daemonPort} hubPort={hub} />);
    act(() => {
      push(liveSnapshot);
    });
    expect(await screen.findByRole("article")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Pair debugger" })).toBeNull();
  });
});

describe("App diagnostics (DT-11)", () => {
  it("adds the rail item only with a diagnosticsPort and runs once on open", async () => {
    const run = vi.fn((): Promise<DoctorOutcome> =>
      Promise.resolve({
        outcome: "report",
        version: "1.1.0",
        platform: "windows/amd64",
        ok: true,
        checks: [],
      }),
    );
    const diagnosticsPort: DiagnosticsPort = { run };
    const { rerender } = render(<App port={daemonPort} hubPort={hubPort} />);
    expect(screen.queryByRole("button", { name: "Diagnostics" })).toBeNull();

    rerender(<App port={daemonPort} hubPort={hubPort} diagnosticsPort={diagnosticsPort} />);
    fireEvent.click(screen.getByRole("button", { name: "Diagnostics" }));

    expect(screen.getByRole("heading", { level: 1, name: "Diagnostics" })).toHaveFocus();
    await waitFor(() => {
      expect(run).toHaveBeenCalledTimes(1);
    });
  });
});

describe("App settings (DT-12)", () => {
  it("adds Settings after Diagnostics only with a settingsPort and loads once", async () => {
    const view: SettingsView = {
      label: "Desk",
      relay: "",
      relay_pin: "",
      proxy: "",
      relay_ca: "",
      audit: false,
      default_label: "machine",
      default_relay: "wss://fallback.example.test",
    };
    const get = vi.fn(() => Promise.resolve(view));
    const settingsPort: SettingsPort = {
      get,
      apply: vi.fn(),
      pickRelayCa: vi.fn(),
      applyLabel: vi.fn(),
    };
    const { rerender } = render(<App port={daemonPort} hubPort={hubPort} />);
    expect(screen.queryByRole("button", { name: "Settings" })).toBeNull();

    rerender(
      <App
        port={daemonPort}
        hubPort={hubPort}
        diagnosticsPort={{ run: vi.fn() }}
        settingsPort={settingsPort}
      />,
    );
    const rail = screen
      .getAllByRole("button")
      .filter((button) =>
        ["Workspace", "Devices", "Diagnostics", "Settings"].includes(button.textContent.trim()),
      );
    expect(rail.map((button) => button.textContent.trim())).toEqual([
      "Workspace",
      "Diagnostics",
      "Settings",
    ]);

    fireEvent.click(screen.getByRole("button", { name: "Settings" }));
    expect(screen.getByRole("heading", { level: 1, name: "Settings" })).toHaveFocus();
    await waitFor(() => {
      expect(get).toHaveBeenCalledTimes(1);
    });
  });
});

describe("App first run without a relay (BF-05)", () => {
  it("leads to Settings and blocks pairing until a relay is set", async () => {
    const port: DaemonPort = {
      current: () => Promise.resolve({ state: "not_configured" }),
      subscribe: () => Promise.resolve(() => undefined),
    };
    render(
      <App
        port={port}
        hubPort={hubPort}
        pairPort={pairPort}
        settingsPort={{
          get: vi.fn(() => new Promise<SettingsView>(() => undefined)),
          apply: vi.fn(),
          pickRelayCa: vi.fn(),
          applyLabel: vi.fn(),
        }}
      />,
    );

    const open = await screen.findByRole("button", { name: "Open Settings" });
    expect(screen.getByRole("button", { name: "Pair new device" })).toBeDisabled();

    fireEvent.click(open);
    expect(screen.getByRole("heading", { level: 1, name: "Settings" })).toHaveFocus();
  });

  it("shows no relay card once the service is configured", async () => {
    const port: DaemonPort = {
      current: () =>
        Promise.resolve({ state: "ready", version: "1.1.0", attached: false, generation: 1 }),
      subscribe: () => Promise.resolve(() => undefined),
    };
    render(
      <App
        port={port}
        hubPort={hubPort}
        pairPort={pairPort}
        settingsPort={{ get: vi.fn(), apply: vi.fn(), pickRelayCa: vi.fn(), applyLabel: vi.fn() }}
      />,
    );

    expect(await screen.findByText("Setu service ready · v1.1.0")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Open Settings" })).toBeNull();
    expect(screen.getByRole("button", { name: "Pair new device" })).toBeEnabled();
  });
});

describe("App audit log (DT-13)", () => {
  it("adds Audit log between Devices and Diagnostics only with an auditPort", async () => {
    const status = vi.fn((): Promise<AuditOutcome> =>
      Promise.resolve({
        outcome: "status",
        chain: {
          integrity: "verified",
          anchor: "verified",
          records: 0,
          broken_at: null,
          problem: null,
          warnings: [],
        },
        summary: null,
      }),
    );
    const auditPort: AuditPort = { status, export: vi.fn() };
    const { rerender } = render(<App port={daemonPort} hubPort={hubPort} />);
    expect(screen.queryByRole("button", { name: "Audit log" })).toBeNull();

    rerender(
      <App
        port={daemonPort}
        hubPort={hubPort}
        devicesPort={fakeDevicesPort()}
        auditPort={auditPort}
        diagnosticsPort={{ run: vi.fn() }}
        settingsPort={{ get: vi.fn(), apply: vi.fn(), pickRelayCa: vi.fn(), applyLabel: vi.fn() }}
      />,
    );
    const rail = screen
      .getAllByRole("button")
      .filter((button) =>
        ["Workspace", "Devices", "Audit log", "Diagnostics", "Settings"].includes(
          button.textContent.trim(),
        ),
      );
    expect(rail.map((button) => button.textContent.trim())).toEqual([
      "Workspace",
      "Devices",
      "Audit log",
      "Diagnostics",
      "Settings",
    ]);

    fireEvent.click(screen.getByRole("button", { name: "Audit log" }));
    expect(
      screen.getByRole("heading", { level: 1, name: "This computer's audit log" }),
    ).toHaveFocus();
    await waitFor(() => {
      expect(status).toHaveBeenCalledTimes(1);
    });
  });
});

describe("App corporate workspace (DT-14)", () => {
  afterEach(() => {
    vi.useRealTimers();
  });

  const solo: CorporateStatus = {
    configured: false,
    mode: "solo",
    org: null,
    relay: null,
    starting: false,
    signed_in: null,
    needs_sign_in: false,
    problem: null,
    label: null,
  };
  const signedOut: CorporateStatus = {
    configured: true,
    mode: "corporate",
    org: "Northstar QA",
    relay: "relay.northstar.example:7000",
    starting: false,
    signed_in: null,
    needs_sign_in: false,
    problem: null,
    label: null,
  };
  const signedIn: CorporateStatus = {
    ...signedOut,
    signed_in: { subject: "alice", expires_at: "2026-12-08T10:30:00Z" },
  };

  function fakeCorporate(initial: CorporateStatus) {
    let pushStatus: (status: CorporateStatus) => void = () => undefined;
    let pushToken: (event: CorporateTokenEvent) => void = () => undefined;
    let markStatus: () => void = () => undefined;
    let markToken: () => void = () => undefined;
    const statusReady = new Promise<void>((resolve) => {
      markStatus = resolve;
    });
    const tokenReady = new Promise<void>((resolve) => {
      markToken = resolve;
    });
    const signIn = vi.fn(() => Promise.resolve<SignInOutcome>({ outcome: "cancelled" }));
    const signOut = vi.fn(() => Promise.resolve<SignOutOutcome>({ outcome: "signed_out" }));
    const status = vi.fn(() => Promise.resolve(initial));
    const switchWorkspace = vi.fn(() =>
      Promise.resolve<SwitchOutcome>({ outcome: "restarting", attached: false }),
    );
    const port: CorporatePort = {
      status,
      signIn,
      signOut,
      switchWorkspace,
      subscribeStatus(cb) {
        pushStatus = cb;
        markStatus();
        return Promise.resolve(() => undefined);
      },
      subscribeToken(cb) {
        pushToken = cb;
        markToken();
        return Promise.resolve(() => undefined);
      },
    };
    return {
      port,
      signIn,
      signOut,
      status,
      switchWorkspace,
      statusReady,
      tokenReady,
      pushStatus: (status: CorporateStatus) => {
        pushStatus(status);
      },
      pushToken: (event: CorporateTokenEvent) => {
        pushToken(event);
      },
    };
  }

  it("opens Solo with no sign-in when no profile is configured", async () => {
    const corporate = fakeCorporate(solo);
    render(
      <App
        port={daemonPort}
        hubPort={hubPort}
        corporate={corporate.port}
        initialCorporate={solo}
      />,
    );
    await waitFor(() => {
      expect(corporate.status).not.toHaveBeenCalled();
    });
    expect(screen.queryByRole("button", { name: "Sign in via SSO" })).toBeNull();
    expect(screen.getByText("This computer · Solo · Local-first")).toBeInTheDocument();
  });

  it("shows the sign-in card and opens the corporate directory from the rail", async () => {
    const { port } = fakeCorporate(signedOut);
    const presence = fakePresencePort();
    render(
      <App
        port={daemonPort}
        hubPort={hubPort}
        corporate={port}
        initialCorporate={signedOut}
        devicesPort={fakeDevicesPort()}
        presencePort={presence.port}
        settingsPort={{ get: vi.fn(), apply: vi.fn(), pickRelayCa: vi.fn(), applyLabel: vi.fn() }}
        diagnosticsPort={{ run: vi.fn() }}
        auditPort={{ status: vi.fn(), export: vi.fn() }}
        pairPort={pairPort}
      />,
    );
    expect(
      screen.getByRole("heading", { name: "Sign in with your organization" }),
    ).toBeInTheDocument();
    expect(screen.getByText("This computer · Northstar QA · Corporate policy")).toBeInTheDocument();
    expect(screen.getByText("Device access is managed by your organization.")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Settings" })).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Sign out" })).toBeNull();
    expect(screen.queryByRole("button", { name: "Pair new device" })).toBeNull();
    expect(screen.getByRole("button", { name: "Audit log" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Diagnostics" })).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "Devices" }));
    expect(screen.getByRole("heading", { level: 1, name: "Devices" })).toBeInTheDocument();
    expect(
      await screen.findByRole("heading", { name: "Organization devices" }),
    ).toBeInTheDocument();
    expect(
      await screen.findByText("Your organization hasn't granted you any devices."),
    ).toBeInTheDocument();
    expect(presence.presence).toHaveBeenCalled();
  });

  it.each([
    { name: "shows", status: signedIn, shown: true },
    { name: "hides, when signed out,", status: signedOut, shown: false },
  ])("$name the organization devices on the Workspace page", async ({ status, shown }) => {
    const { port } = fakeCorporate(status);
    render(
      <App
        port={{
          current: () =>
            Promise.resolve({ state: "ready", version: "1.1.0", attached: false, generation: 1 }),
          subscribe: () => Promise.resolve(() => undefined),
        }}
        hubPort={hubPort}
        corporate={port}
        initialCorporate={status}
        devicesPort={fakeDevicesPort()}
        presencePort={fakePresencePort().port}
      />,
    );

    expect(await screen.findByText(/Setu service ready/)).toBeInTheDocument();
    expect(screen.queryByRole("heading", { name: "Organization devices" }) !== null).toBe(shown);
    expect(screen.queryByRole("heading", { name: "Saved devices" })).toBeNull();
  });

  it("keeps Devices hidden in corporate without a presence port", () => {
    const { port } = fakeCorporate(signedOut);
    render(
      <App
        port={daemonPort}
        hubPort={hubPort}
        corporate={port}
        initialCorporate={signedOut}
        devicesPort={fakeDevicesPort()}
      />,
    );
    expect(screen.queryByRole("button", { name: "Devices" })).toBeNull();
  });

  it("shows the signed-in subject and expiry, and updates on token_updated", async () => {
    const corporate = fakeCorporate(signedIn);
    const { hub, push } = fakeHub();
    render(
      <App
        port={daemonPort}
        hubPort={hub}
        corporate={corporate.port}
        initialCorporate={signedIn}
      />,
    );
    await corporate.tokenReady;
    act(() => {
      push(liveSnapshot);
    });
    expect(await screen.findByRole("article")).toBeInTheDocument();
    expect(screen.getByText(/Signed in as alice/)).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Sign in via SSO" })).toBeNull();

    act(() => {
      corporate.pushToken({
        kind: "updated",
        subject: "alice",
        expires_at: "2026-12-09T11:00:00Z",
      });
    });
    await waitFor(() => {
      expect(document.body.textContent).not.toContain(
        new Date("2026-12-08T10:30:00Z").toLocaleString(),
      );
    });
    expect(document.body.textContent).toContain(new Date("2026-12-09T11:00:00Z").toLocaleString());
  });

  it("shows the rejection copy after identity_rejected", async () => {
    const corporate = fakeCorporate(signedIn);
    render(
      <App
        port={daemonPort}
        hubPort={hubPort}
        corporate={corporate.port}
        initialCorporate={signedIn}
      />,
    );
    await corporate.tokenReady;
    act(() => {
      corporate.pushToken({ kind: "rejected" });
    });
    expect(
      await screen.findByText("The new token was rejected. Sign in again."),
    ).toBeInTheDocument();
  });

  it("replaces the signed-in line with the expired copy on needs_sign_in", async () => {
    const corporate = fakeCorporate(signedIn);
    render(
      <App
        port={daemonPort}
        hubPort={hubPort}
        corporate={corporate.port}
        initialCorporate={signedIn}
      />,
    );
    await corporate.statusReady;
    act(() => {
      corporate.pushStatus({
        ...signedIn,
        signed_in: null,
        needs_sign_in: true,
        problem: "expired",
      });
    });
    expect(
      await screen.findByText("Your corporate session expired. Sign in via SSO to resume."),
    ).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Sign in via SSO" })).toBeInTheDocument();
  });

  it("shows the missing-profile copy when the persisted mode is corporate", () => {
    const { port } = fakeCorporate({
      ...solo,
      problem: "profile",
    });
    render(
      <App
        port={daemonPort}
        hubPort={hubPort}
        corporate={port}
        initialCorporate={{ ...solo, problem: "profile" }}
      />,
    );
    expect(
      screen.getByText("Corporate configuration is missing or invalid. Ask your IT administrator."),
    ).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Sign in via SSO" })).toBeNull();
  });

  it("shows a blocking alert when the initial status cannot be loaded", () => {
    const { port } = fakeCorporate(solo);
    render(<App port={daemonPort} hubPort={hubPort} corporate={port} initialCorporate={null} />);
    expect(screen.getByRole("alert")).toHaveTextContent(
      "Couldn't load the workspace. Restart Setu.",
    );
    expect(screen.queryByRole("heading", { name: "Workspace" })).toBeNull();
  });

  it("opens the switch dialog and reports a refused switch", async () => {
    const corporate = fakeCorporate(signedIn);
    const switchMock = vi.fn(() =>
      Promise.resolve<SwitchOutcome>({ outcome: "live_sessions", count: 1 }),
    );
    corporate.port.switchWorkspace = switchMock;
    render(
      <App
        port={daemonPort}
        hubPort={hubPort}
        corporate={corporate.port}
        initialCorporate={signedIn}
      />,
    );
    fireEvent.click(screen.getByRole("button", { name: "Switch workspace" }));
    fireEvent.click(screen.getByRole("button", { name: /Solo/ }));
    expect(
      await screen.findByText("End your live sessions before switching workspaces."),
    ).toBeInTheDocument();
    expect(switchMock).toHaveBeenCalledWith("solo");
  });

  it("shows the corporate label read-only and omits it without one", () => {
    const labeled: CorporateStatus = { ...signedIn, label: "Design Studio" };
    const { port } = fakeCorporate(labeled);
    const { unmount } = render(
      <App port={daemonPort} hubPort={hubPort} corporate={port} initialCorporate={labeled} />,
    );
    expect(
      screen.getByText("Phones see this computer as “Design Studio” (unverified)."),
    ).toBeInTheDocument();
    expect(screen.queryByRole("textbox", { name: /label/i })).toBeNull();
    unmount();

    const { port: unlabeled } = fakeCorporate(signedOut);
    render(
      <App
        port={daemonPort}
        hubPort={hubPort}
        corporate={unlabeled}
        initialCorporate={signedOut}
      />,
    );
    expect(screen.queryByText(/Phones see this computer as/)).toBeNull();
  });

  it("signs out at once with no live session and returns to the sign-in card", async () => {
    const corporate = fakeCorporate(signedIn);
    render(
      <App
        port={daemonPort}
        hubPort={hubPort}
        corporate={corporate.port}
        initialCorporate={signedIn}
      />,
    );
    await act(async () => {
      await corporate.statusReady;
    });
    fireEvent.click(screen.getByRole("button", { name: "Sign out" }));
    expect(corporate.signOut).toHaveBeenCalledTimes(1);
    await act(async () => {
      corporate.pushStatus(signedOut);
      await Promise.resolve();
    });

    expect(
      screen.getByRole("heading", { name: "Sign in with your organization" }),
    ).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Sign out" })).toBeNull();
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("corporate Settings changes only the computer name", async () => {
    const { port } = fakeCorporate(signedIn);
    const apply = vi.fn();
    const applyLabel = vi.fn(() => Promise.resolve<ApplyOutcome>({ outcome: "applied" }));
    render(
      <App
        port={daemonPort}
        hubPort={hubPort}
        corporate={port}
        initialCorporate={signedIn}
        settingsPort={{
          get: () =>
            Promise.resolve({
              label: "Desk",
              relay: "wss://solo.example.test",
              relay_pin: "",
              proxy: "",
              relay_ca: "",
              audit: false,
              default_label: "machine",
              default_relay: null,
            }),
          apply,
          pickRelayCa: vi.fn(),
          applyLabel,
        }}
      />,
    );
    fireEvent.click(screen.getByRole("button", { name: "Settings" }));
    const name = await screen.findByLabelText("Computer name");
    expect(screen.queryByLabelText("Custom relay URL")).toBeNull();
    expect(screen.queryByDisplayValue("wss://solo.example.test")).toBeNull();
    expect(screen.getByText("relay.northstar.example:7000")).toBeInTheDocument();

    fireEvent.change(name, { target: { value: "Lab" } });
    fireEvent.click(screen.getByRole("button", { name: "Apply and restart" }));
    expect(
      await screen.findByText("Settings applied. The Setu service is restarting."),
    ).toBeInTheDocument();
    expect(applyLabel).toHaveBeenCalledWith("Lab");
    expect(apply).not.toHaveBeenCalled();
  });

  it("names the Solo workspace Solo even when a corporate profile is configured", async () => {
    const configured: CorporateStatus = { ...signedOut, mode: "solo" };
    const corporate = fakeCorporate(configured);
    render(
      <App
        port={daemonPort}
        hubPort={hubPort}
        corporate={corporate.port}
        initialCorporate={configured}
      />,
    );
    await act(async () => {
      await corporate.statusReady;
    });
    const picker = screen.getByRole("button", { name: "Switch workspace" });
    expect(picker).toHaveTextContent("SoloSolo mode");

    // Picking the workspace that is already open closes the dialog and must
    // not restart the app.
    fireEvent.click(picker);
    fireEvent.click(screen.getByRole("button", { name: /Local pairing without an account/ }));
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(corporate.switchWorkspace).not.toHaveBeenCalled();
  });

  it("Solo never shows the corporate label line", () => {
    const { port } = fakeCorporate(solo);
    render(<App port={daemonPort} hubPort={hubPort} corporate={port} initialCorporate={solo} />);
    expect(screen.queryByText(/Phones see this computer as/)).toBeNull();
  });

  it("P13: shows the credential expiry but never a session countdown or warning", async () => {
    vi.useFakeTimers({
      toFake: ["setTimeout", "clearTimeout", "setInterval", "clearInterval", "Date"],
    });
    const soon: CorporateStatus = {
      ...signedOut,
      signed_in: {
        subject: "alice",
        expires_at: new Date(Date.now() + 2 * 60 * 1000).toISOString(),
      },
    };
    const corporate = fakeCorporate(soon);
    render(
      <App
        port={daemonPort}
        hubPort={hubPort}
        corporate={corporate.port}
        initialCorporate={soon}
      />,
    );
    await act(async () => {
      await corporate.statusReady;
      await corporate.tokenReady;
    });

    expect(screen.getByText(/Signed in as alice/)).toBeInTheDocument();
    expect(screen.queryByText(/minutes? left/i)).toBeNull();
    expect(screen.queryByText(/time limit/i)).toBeNull();

    act(() => {
      vi.advanceTimersByTime(5 * 60 * 1000);
    });
    expect(screen.getByText(/Signed in as alice/)).toBeInTheDocument();
    expect(screen.queryByText(/minutes? left/i)).toBeNull();
    expect(screen.queryByText(/time limit/i)).toBeNull();
  });

  it("never renders a token, OIDC token or auth URL", () => {
    const corporate = fakeCorporate(signedIn);
    render(
      <App
        port={daemonPort}
        hubPort={hubPort}
        corporate={corporate.port}
        initialCorporate={signedIn}
      />,
    );
    const text = document.body.textContent;
    expect(text).not.toContain("HEADER.PAYLOAD.SIGNATURE");
    expect(text).not.toContain("OIDC-REFRESH");
    expect(text).not.toContain("OIDC-ACCESS");
    expect(text).not.toContain("/callback?code=");
  });
});
