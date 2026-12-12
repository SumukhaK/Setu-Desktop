import { useCallback, useEffect, useRef, useState } from "react";

import type { PresenceOutcome, PresencePort } from "../features/devices/presencePort";
import type { Clock } from "./clock";
import { initialPresenceState, reducePresence } from "./presenceStore";
import type { PresenceState } from "./presenceStore";

const POLL_MS = 30_000;
const FRESH_MS = 60_000;

export interface PresenceView extends PresenceState {
  refresh: () => void;
}

export function usePresence(
  port: PresencePort,
  clock: Clock,
  epoch: number,
  enabled: boolean,
): PresenceView {
  const [state, setState] = useState(initialPresenceState);
  const [, setTick] = useState(0);
  const request = useRef(0);
  const lastEpoch = useRef(epoch);

  const fetchPresence = useCallback(async () => {
    if (!enabled) {
      return;
    }
    const current = ++request.current;
    let outcome: PresenceOutcome;
    try {
      outcome = await port.presence();
    } catch {
      outcome = { outcome: "failed", code: null };
    }
    if (current !== request.current) {
      return;
    }
    setState((previous) => reducePresence(previous, outcome, clock.now()));
  }, [port, clock, enabled]);

  useEffect(() => {
    if (!enabled) {
      return;
    }
    void fetchPresence();
    const poll = setInterval(() => {
      void fetchPresence();
    }, POLL_MS);
    const focus = () => {
      void fetchPresence();
    };
    window.addEventListener("focus", focus);
    return () => {
      clearInterval(poll);
      window.removeEventListener("focus", focus);
      // A response from this lifecycle must never apply after it ends.
      request.current += 1;
    };
  }, [enabled, fetchPresence]);

  // The hub bumps its epoch after events.dropped, a reconnect or a tray
  // restore; the next presence snapshot is the resync (P21).
  useEffect(() => {
    const previous = lastEpoch.current;
    lastEpoch.current = epoch;
    if (enabled && epoch > previous) {
      void fetchPresence();
    }
  }, [epoch, enabled, fetchPresence]);

  // One timer flips a successful snapshot to "Last seen unknown" without
  // waiting for the next poll.
  useEffect(() => {
    if (!enabled || state.receivedAt === null || state.lastFailed) {
      return;
    }
    const remaining = FRESH_MS - (clock.now() - state.receivedAt);
    if (remaining <= 0) {
      return;
    }
    const timer = setTimeout(() => {
      setTick((tick) => tick + 1);
    }, remaining);
    return () => {
      clearTimeout(timer);
    };
  }, [enabled, clock, state.receivedAt, state.lastFailed]);

  const refresh = useCallback(() => {
    void fetchPresence();
  }, [fetchPresence]);

  return { ...state, refresh };
}
