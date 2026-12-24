import { connectMessage } from "../devices/devicesPort";
import type { ConnectOutcome } from "../pair/pairPort";
import type { WorkspaceMode } from "./corporatePort";

export interface Recovery {
  message: string;
  action: "sign_in" | null;
}

function corporateRecovery(outcome: ConnectOutcome): Recovery | null {
  switch (outcome.outcome) {
    case "denied":
      return {
        message: "Sign in with your organization to connect.",
        action: "sign_in",
      };
    case "token_invalid":
      return {
        message: "Your corporate token is invalid. Sign in via SSO to recover.",
        action: "sign_in",
      };
    case "token_expired":
      return {
        message: "Your corporate session expired. Sign in via SSO to resume.",
        action: "sign_in",
      };
    case "no_grant":
      return {
        message: "You don't have access to this device. Ask your IT administrator for access.",
        action: null,
      };
    case "revoked":
      return {
        message: "Your access was revoked by your administrator.",
        action: null,
      };
    case "blocked":
      return {
        message:
          "Debugging is restricted by your organization's device policy. Contact your IT administrator.",
        action: null,
      };
    case "unavailable":
      return { message: "The phone is offline or can't be reached.", action: null };
    default: {
      const message = connectMessage(outcome);
      return message === null ? null : { message, action: null };
    }
  }
}

/** One message and at most one recovery action for a connect outcome. */
export function recoveryOf(outcome: ConnectOutcome, mode: WorkspaceMode): Recovery | null {
  if (mode === "corporate") {
    return corporateRecovery(outcome);
  }
  const message = connectMessage(outcome);
  return message === null ? null : { message, action: null };
}
