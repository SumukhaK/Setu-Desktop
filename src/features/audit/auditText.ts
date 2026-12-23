import type { AuditOutcome, ExportOutcome, Integrity } from "./auditPort";

export type Tone = "good" | "warning" | "critical";

export function integrityView(integrity: Integrity): [string, Tone, string] {
  switch (integrity) {
    case "verified":
      return ["Verified", "good", "The hash chain and signed anchor verified."];
    case "unverified":
      return [
        "Unverified",
        "warning",
        "The hash chain can be valid while the anchor or its verification key is unavailable.",
      ];
    case "tampered":
      return [
        "Tampered",
        "critical",
        "An invalid chain or anchor was detected. Preserve the files and contact your security team before relying on this report.",
      ];
  }
}

export function statusProblem(outcome: Exclude<AuditOutcome, { outcome: "status" }>): string {
  switch (outcome.outcome) {
    case "disabled":
      return "Audit is off for this workspace. You can turn it on in Settings.";
    case "not_ready":
      return "The Setu service isn't ready. Try again when it is.";
    case "timed_out":
      return "Verification took too long. Try again.";
    case "failed":
      return "Couldn't verify the audit log. Try again.";
  }
}

export function exportText(outcome: ExportOutcome): string {
  switch (outcome.outcome) {
    case "saved": {
      const base = `Report saved to ${outcome.path}.`;
      return outcome.tampered
        ? `${base} The log failed verification, so the file name is marked tampered.`
        : base;
    }
    case "invalid_dates":
      return "Enter dates as YYYY-MM-DD, with the start on or before the end.";
    case "disabled":
      return "Audit is off for this workspace, so there's nothing to export.";
    case "not_ready":
      return "The Setu service isn't ready. Try again when it is.";
    case "timed_out":
      return "The report took too long. Try again.";
    case "failed":
      return "Couldn't create the report. Try again.";
    case "cancelled":
      return "No folder chosen, so the report wasn't saved.";
    case "save_failed":
      return "Couldn't save the report there. Choose another folder.";
  }
}
