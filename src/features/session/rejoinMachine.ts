import type { LiveSession } from "../../state/sessionStore";

export const HOLD_AFTER_MS = 10_000;

export type RejoinView =
  { kind: "none" } | { kind: "holding" } | { kind: "lost"; tunnelId: string; refused: boolean };

export function rejoinViewOf(
  session: LiveSession,
  now: number,
  dismissed: ReadonlySet<string>,
  attachedSince: number | null,
): RejoinView {
  let latestLost: { tunnelId: string; at: number; refused: boolean } | null = null;
  let latestUpAt: number | null = null;
  let holding = false;

  for (const [tunnelId, tunnel] of Object.entries(session.tunnels)) {
    if (tunnel.state === "lost") {
      // Local ADB attaching after the loss means the session was reattached by
      // Connect ADB, which opens a new tunnel the SDK sends no events for
      // (BF-01). A stale attachment from before the loss stays older than
      // `at`, so it cannot hide a fresh loss.
      if (attachedSince !== null && attachedSince > tunnel.at) {
        continue;
      }
      if (!dismissed.has(tunnelId) && (latestLost === null || tunnel.at > latestLost.at)) {
        latestLost = {
          tunnelId,
          at: tunnel.at,
          refused: tunnel.reason === "rejoin_refused",
        };
      }
    } else if (tunnel.state === "up") {
      if (latestUpAt === null || tunnel.at > latestUpAt) {
        latestUpAt = tunnel.at;
      }
    } else if (now - tunnel.since >= HOLD_AFTER_MS) {
      holding = true;
    }
  }

  if (latestLost !== null && (latestUpAt === null || latestLost.at > latestUpAt)) {
    return { kind: "lost", tunnelId: latestLost.tunnelId, refused: latestLost.refused };
  }
  return holding ? { kind: "holding" } : { kind: "none" };
}

export function nextWakeAt(session: LiveSession, now: number): number | null {
  let next: number | null = null;
  for (const tunnel of Object.values(session.tunnels)) {
    if (tunnel.state === "down") {
      const wake = tunnel.since + HOLD_AFTER_MS;
      if (wake > now && (next === null || wake < next)) {
        next = wake;
      }
    }
  }
  return next;
}
