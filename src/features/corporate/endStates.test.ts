import { describe, expect, it } from "vitest";

import { connectMessage } from "../devices/devicesPort";
import type { ConnectOutcome } from "../pair/pairPort";
import { recoveryOf } from "./endStates";

const connectedOutcome: ConnectOutcome = {
  outcome: "connected",
  session_id: "s1",
  device_id: "pixel-7",
  adb_addr: "127.0.0.1:41377",
};
const cancelledOutcome: ConnectOutcome = { outcome: "cancelled" };

const outcomes: ConnectOutcome[] = [
  connectedOutcome,
  cancelledOutcome,
  { outcome: "malformed" },
  { outcome: "not_ready" },
  { outcome: "already_pending" },
  { outcome: "bad_code" },
  { outcome: "unavailable" },
  { outcome: "not_paired" },
  { outcome: "revoked" },
  { outcome: "denied" },
  { outcome: "token_invalid" },
  { outcome: "token_expired" },
  { outcome: "no_grant" },
  { outcome: "blocked" },
  { outcome: "failed", code: null },
  { outcome: "failed", code: -32099 },
];

describe("recoveryOf", () => {
  it("maps every corporate denial and end state to the DT-16 copy", () => {
    const cases: Array<[ConnectOutcome, string, "sign_in" | null]> = [
      [{ outcome: "denied" }, "Sign in with your organization to connect.", "sign_in"],
      [
        { outcome: "token_invalid" },
        "Your corporate token is invalid. Sign in via SSO to recover.",
        "sign_in",
      ],
      [
        { outcome: "token_expired" },
        "Your corporate session expired. Sign in via SSO to resume.",
        "sign_in",
      ],
      [
        { outcome: "no_grant" },
        "You don't have access to this device. Ask your IT administrator for access.",
        null,
      ],
      [{ outcome: "revoked" }, "Your access was revoked by your administrator.", null],
      [
        { outcome: "blocked" },
        "Debugging is restricted by your organization's device policy. Contact your IT administrator.",
        null,
      ],
      [{ outcome: "unavailable" }, "The phone is offline or can't be reached.", null],
    ];

    for (const [outcome, message, action] of cases) {
      expect(recoveryOf(outcome, "corporate")).toEqual({ message, action });
    }
  });

  it("returns null for connected and cancelled in both modes", () => {
    for (const mode of ["corporate", "solo"] as const) {
      expect(recoveryOf(connectedOutcome, mode)).toBeNull();
      expect(recoveryOf(cancelledOutcome, mode)).toBeNull();
    }
  });

  it("keeps today's connect copy and never offers an action in Solo", () => {
    for (const outcome of outcomes) {
      const expected = connectMessage(outcome);
      if (expected === null) {
        expect(recoveryOf(outcome, "solo")).toBeNull();
      } else {
        expect(recoveryOf(outcome, "solo")).toEqual({
          message: expected,
          action: null,
        });
      }
    }
  });

  it("uses the existing connect copy for corporate outcomes outside the table", () => {
    for (const outcome of outcomes) {
      const handled = [
        "denied",
        "token_invalid",
        "token_expired",
        "no_grant",
        "revoked",
        "blocked",
        "unavailable",
      ].includes(outcome.outcome);
      if (handled) {
        continue;
      }
      const expected = connectMessage(outcome);
      if (expected === null) {
        expect(recoveryOf(outcome, "corporate")).toBeNull();
      } else {
        expect(recoveryOf(outcome, "corporate")).toEqual({
          message: expected,
          action: null,
        });
      }
    }
  });
});
