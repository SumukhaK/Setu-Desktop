export interface PresenceRow {
  device_id: string;
  online: boolean;
  sessions: number;
  nickname: string | null;
}

export type PresenceOutcome =
  | { outcome: "listed"; devices: PresenceRow[] }
  | { outcome: "not_ready" }
  | { outcome: "sign_in_needed" }
  | { outcome: "revoked" }
  | { outcome: "timed_out" }
  | { outcome: "failed"; code: number | null };

export interface PresencePort {
  presence(): Promise<PresenceOutcome>;
}

const NOT_READY = "The Setu service isn't ready yet. Try again in a moment.";
const RELAY_UNREACHABLE = "Couldn't reach your organization's relay. Availability is unknown.";

export function presenceMessage(outcome: PresenceOutcome): string | null {
  switch (outcome.outcome) {
    case "listed":
      return null;
    case "not_ready":
      return NOT_READY;
    case "sign_in_needed":
      return "Sign in with your organization to see your devices.";
    case "revoked":
      return "Your access was revoked. Contact your administrator.";
    case "timed_out":
      return RELAY_UNREACHABLE;
    case "failed":
      return outcome.code === null
        ? RELAY_UNREACHABLE
        : `${RELAY_UNREACHABLE} (error ${String(outcome.code)})`;
  }
}
