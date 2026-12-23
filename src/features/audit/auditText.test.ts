import { describe, expect, it } from "vitest";

import type { AuditOutcome, ExportOutcome } from "./auditPort";
import { exportText, integrityView, statusProblem } from "./auditText";

describe("audit text", () => {
  it.each([
    ["verified", ["Verified", "good", "The hash chain and signed anchor verified."]],
    [
      "unverified",
      [
        "Unverified",
        "warning",
        "The hash chain can be valid while the anchor or its verification key is unavailable.",
      ],
    ],
    [
      "tampered",
      [
        "Tampered",
        "critical",
        "An invalid chain or anchor was detected. Preserve the files and contact your security team before relying on this report.",
      ],
    ],
  ] as const)("maps integrity %s", (integrity, expected) => {
    expect(integrityView(integrity)).toEqual(expected);
  });

  it.each<[Exclude<AuditOutcome, { outcome: "status" }>, string]>([
    [{ outcome: "disabled" }, "Audit is off for this workspace. You can turn it on in Settings."],
    [{ outcome: "not_ready" }, "The Setu service isn't ready. Try again when it is."],
    [{ outcome: "timed_out" }, "Verification took too long. Try again."],
    [{ outcome: "failed", code: -32603 }, "Couldn't verify the audit log. Try again."],
  ])("maps status problem %j", (outcome, copy) => {
    expect(statusProblem(outcome)).toBe(copy);
  });

  it.each<[ExportOutcome, string]>([
    [
      { outcome: "saved", path: "C:/Downloads/a.json", tampered: false },
      "Report saved to C:/Downloads/a.json.",
    ],
    [
      { outcome: "saved", path: "C:/Downloads/a.json", tampered: true },
      "Report saved to C:/Downloads/a.json. The log failed verification, so the file name is marked tampered.",
    ],
    [
      { outcome: "invalid_dates" },
      "Enter dates as YYYY-MM-DD, with the start on or before the end.",
    ],
    [{ outcome: "disabled" }, "Audit is off for this workspace, so there's nothing to export."],
    [{ outcome: "not_ready" }, "The Setu service isn't ready. Try again when it is."],
    [{ outcome: "timed_out" }, "The report took too long. Try again."],
    [{ outcome: "failed", code: null }, "Couldn't create the report. Try again."],
    [{ outcome: "save_failed" }, "Couldn't save the report there. Choose another folder."],
  ])("maps export text %j", (outcome, copy) => {
    expect(exportText(outcome)).toBe(copy);
  });
});
