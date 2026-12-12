import { presenceMessage } from "../features/devices/presencePort";
import type { PresenceOutcome, PresenceRow } from "../features/devices/presencePort";

export type Availability = "online" | "offline" | "unknown";

export interface PresenceState {
  rows: PresenceRow[];
  receivedAt: number | null;
  lastFailed: boolean;
  message: string | null;
}

export const initialPresenceState: PresenceState = {
  rows: [],
  receivedAt: null,
  lastFailed: false,
  message: null,
};

const FRESH_FOR_MS = 60_000;

export function reducePresence(
  state: PresenceState,
  outcome: PresenceOutcome,
  at: number,
): PresenceState {
  if (outcome.outcome === "listed") {
    return {
      rows: outcome.devices,
      receivedAt: at,
      lastFailed: false,
      message: null,
    };
  }
  return { ...state, lastFailed: true, message: presenceMessage(outcome) };
}

export function availabilityOf(state: PresenceState, row: PresenceRow, now: number): Availability {
  if (state.receivedAt === null || state.lastFailed || now - state.receivedAt >= FRESH_FOR_MS) {
    return "unknown";
  }
  return row.online ? "online" : "offline";
}
