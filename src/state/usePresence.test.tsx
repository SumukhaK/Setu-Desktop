import { act, renderHook } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import type { PresenceOutcome, PresencePort, PresenceRow } from "../features/devices/presencePort";
import { availabilityOf } from "./presenceStore";
import type { Clock } from "./clock";
import { usePresence } from "./usePresence";

const row: PresenceRow = {
  device_id: "dev-A",
  online: true,
  sessions: 2,
  nickname: "Lab phone",
};

function listed(devices: PresenceRow[]): PresenceOutcome {
  return { outcome: "listed", devices };
}

function deferred<T>() {
  let resolve!: (value: T) => void;
  const promise = new Promise<T>((settle) => {
    resolve = settle;
  });
  return { promise, resolve };
}

function fakePort() {
  const presence = vi.fn((): Promise<PresenceOutcome> => Promise.resolve(listed([row])));
  const port: PresencePort = { presence };
  return { port, presence };
}

async function flush() {
  await act(async () => {
    await Promise.resolve();
  });
}

describe("usePresence", () => {
  let now = 0;
  const clock: Clock = { now: () => now };

  beforeEach(() => {
    now = 0;
    vi.useFakeTimers();
  });

  afterEach(() => {
    vi.useRealTimers();
  });

  it("fetches once on mount and then every 30 s", async () => {
    const { port, presence } = fakePort();
    renderHook(() => usePresence(port, clock, 0, true));
    expect(presence).toHaveBeenCalledTimes(1);
    await flush();
    await act(async () => {
      await vi.advanceTimersByTimeAsync(30_000);
    });
    expect(presence).toHaveBeenCalledTimes(2);
    await act(async () => {
      await vi.advanceTimersByTimeAsync(30_000);
    });
    expect(presence).toHaveBeenCalledTimes(3);
  });

  it("fetches on window focus", async () => {
    const { port, presence } = fakePort();
    renderHook(() => usePresence(port, clock, 0, true));
    await flush();
    act(() => {
      window.dispatchEvent(new Event("focus"));
    });
    expect(presence).toHaveBeenCalledTimes(2);
  });

  it("fetches when the epoch increases and not when it stays", async () => {
    const { port, presence } = fakePort();
    const { rerender } = renderHook(({ epoch }) => usePresence(port, clock, epoch, true), {
      initialProps: { epoch: 3 },
    });
    await flush();
    expect(presence).toHaveBeenCalledTimes(1);

    rerender({ epoch: 3 });
    await flush();
    expect(presence).toHaveBeenCalledTimes(1);

    rerender({ epoch: 4 });
    await flush();
    expect(presence).toHaveBeenCalledTimes(2);
  });

  it("drops a response that is older than one already applied", async () => {
    const first = deferred<PresenceOutcome>();
    const second = deferred<PresenceOutcome>();
    let calls = 0;
    const presence = vi.fn((): Promise<PresenceOutcome> =>
      calls++ === 0 ? first.promise : second.promise,
    );
    const { result } = renderHook(() => usePresence({ presence }, clock, 0, true));

    act(() => {
      window.dispatchEvent(new Event("focus"));
    });
    await act(async () => {
      second.resolve(listed([row]));
      await Promise.resolve();
    });
    await act(async () => {
      first.resolve(listed([]));
      await Promise.resolve();
    });

    expect(result.current.rows).toEqual([row]);
  });

  it("maps a rejected invoke to the failed message and keeps any rows", async () => {
    const presence = vi.fn((): Promise<PresenceOutcome> => Promise.reject(new Error("invoke")));
    const { result } = renderHook(() => usePresence({ presence }, clock, 0, true));
    await flush();

    expect(result.current.rows).toEqual([]);
    expect(result.current.lastFailed).toBe(true);
    expect(result.current.message).toBe(
      "Couldn't reach your organization's relay. Availability is unknown.",
    );
  });

  it("flips a stale snapshot to unknown at 60 s without polling for the flip", async () => {
    let fresh = true;
    const presence = vi.fn((): Promise<PresenceOutcome> =>
      fresh ? Promise.resolve(listed([row])) : new Promise(() => undefined),
    );
    const { result } = renderHook(() => usePresence({ presence }, clock, 0, true));
    await flush();
    expect(result.current.rows).toEqual([row]);

    fresh = false;
    now = 30_000;
    await act(async () => {
      await vi.advanceTimersByTimeAsync(30_000);
    });
    const calls = presence.mock.calls.length;

    now = 60_000;
    await act(async () => {
      await vi.advanceTimersByTimeAsync(30_000);
    });
    expect(result.current.rows).toEqual([row]);
    expect(availabilityOf(result.current, row, now)).toBe("unknown");

    const afterFlip = presence.mock.calls.length;
    await act(async () => {
      await vi.advanceTimersByTimeAsync(500);
    });
    expect(presence.mock.calls.length).toBe(afterFlip);
    expect(afterFlip).toBe(calls + 1);
  });

  it("does nothing while disabled or after unmount", async () => {
    const { port, presence } = fakePort();
    const disabled = renderHook(() => usePresence(port, clock, 0, false));
    await act(async () => {
      await vi.advanceTimersByTimeAsync(90_000);
    });
    act(() => {
      window.dispatchEvent(new Event("focus"));
    });
    expect(presence).not.toHaveBeenCalled();
    disabled.unmount();

    const enabled = renderHook(() => usePresence(port, clock, 0, true));
    await flush();
    expect(presence).toHaveBeenCalledTimes(1);
    enabled.unmount();

    act(() => {
      window.dispatchEvent(new Event("focus"));
    });
    await act(async () => {
      await vi.advanceTimersByTimeAsync(90_000);
    });
    expect(presence).toHaveBeenCalledTimes(1);
  });
});
