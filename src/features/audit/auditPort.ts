export type Integrity = "verified" | "unverified" | "tampered";

export interface ChainView {
  integrity: Integrity;
  anchor: string;
  records: number;
  broken_at: number | null;
  problem: string | null;
  warnings: string[];
}

export interface SessionRow {
  device: string;
  transport: string;
  start: string;
  end: string;
  end_reason: string;
}

export interface AuditSummary {
  records: number;
  sessions: number;
  operations: number;
  denials: number;
  first_event: string | null;
  last_event: string | null;
  recent: SessionRow[];
}

export type AuditOutcome =
  | { outcome: "status"; chain: ChainView; summary: AuditSummary | null }
  | { outcome: "disabled" }
  | { outcome: "not_ready" }
  | { outcome: "timed_out" }
  | { outcome: "failed"; code: number | null };

export type ReportFormat = "json" | "csv" | "html";

export interface ExportInput {
  format: ReportFormat;
  since: string;
  until: string;
}

export type ExportOutcome =
  | { outcome: "saved"; path: string; tampered: boolean }
  | { outcome: "invalid_dates" }
  | { outcome: "cancelled" }
  | { outcome: "disabled" }
  | { outcome: "not_ready" }
  | { outcome: "timed_out" }
  | { outcome: "failed"; code: number | null }
  | { outcome: "save_failed" };

export interface AuditPort {
  status(): Promise<AuditOutcome>;
  /** `chooseFolder` opens a native folder picker; otherwise Downloads is used. */
  export(input: ExportInput, chooseFolder: boolean): Promise<ExportOutcome>;
}
