import { describe, expect, it } from "vitest";

import type { PresenceOutcome, PresenceRow } from "../features/devices/presencePort";
import { availabilityOf, initialPresenceState, reducePresence } from "./presenceStore";

const online: PresenceRow = {
  device_id: "dev-A",
  online: true,
  sessions: 2,
  nickname: "Lab phone",
};
const offline: PresenceRow = {
  device_id: "dev-B",
  online: false,
  sessions: 0,
  nickname: null,
};

function listed(devices: PresenceRow[]): PresenceOutcome {
  return { outcome: "listed", devices };
}

describe("presenceStore", () => {
  it("keeps an online or offline row fresh until exactly 60 000 ms", () => {
    const state = reducePresence(initialPresenceState, listed([online, offline]), 1_000);
    expect(availabilityOf(state, online, 60_999)).toBe("online");
    expect(availabilityOf(state, offline, 60_999)).toBe("offline");
    expect(availabilityOf(state, online, 61_000)).toBe("unknown");
    expect(availabilityOf(state, offline, 61_000)).toBe("unknown");
  });

  it("is unknown when no snapshot has ever been applied", () => {
    expect(availabilityOf(initialPresenceState, online, 0)).toBe("unknown");
    expect(initialPresenceState.receivedAt).toBeNull();
    expect(initialPresenceState.lastFailed).toBe(false);
    expect(initialPresenceState.message).toBeNull();
  });

  it("keeps the rows on a failure and makes every row unknown until a later success", () => {
    const fresh = reducePresence(initialPresenceState, listed([online]), 1_000);
    const failed = reducePresence(fresh, { outcome: "sign_in_needed" }, 2_000);
    expect(failed.rows).toEqual([online]);
    expect(failed.receivedAt).toBe(1_000);
    expect(failed.lastFailed).toBe(true);
    expect(failed.message).toBe("Sign in with your organization to see your devices.");
    expect(availabilityOf(failed, online, 2_000)).toBe("unknown");

    const recovered = reducePresence(failed, listed([online]), 3_000);
    expect(recovered.rows).toEqual([online]);
    expect(recovered.lastFailed).toBe(false);
    expect(recovered.message).toBeNull();
    expect(recovered.receivedAt).toBe(3_000);
    expect(availabilityOf(recovered, online, 3_000)).toBe("online");
  });

  it("reports a revoked device as offline, not as an error", () => {
    const revoked: PresenceRow = {
      device_id: "dev-C",
      online: false,
      sessions: 0,
      nickname: null,
    };
    const state = reducePresence(initialPresenceState, listed([revoked]), 0);
    expect(availabilityOf(state, revoked, 0)).toBe("offline");
  });

  it("forwards only the four fields the native bridge forwards", () => {
    // `connected_at` is deliberately absent: the Rust command drops it (P08),
    // and `transport` is the phone-to-relay path, not the session path (P09).
    const expected = ["device_id", "nickname", "online", "sessions"];
    const state = reducePresence(initialPresenceState, listed([online, offline]), 1_000);
    for (const row of state.rows) {
      expect(Object.keys(row).sort()).toEqual(expected);
    }
  });
});
