// Type-only corporate port (AD-9): implementations live in platform/tauri.ts.

export type WorkspaceMode = "solo" | "corporate";

export type CorporateProblem = "profile" | "expired" | "invalid_token" | "daemon";

export interface CorporateSignedIn {
  subject: string;
  expires_at: string;
}

export interface CorporateStatus {
  configured: boolean;
  mode: WorkspaceMode;
  org: string | null;
  relay: string | null;
  starting: boolean;
  signed_in: CorporateSignedIn | null;
  needs_sign_in: boolean;
  problem: CorporateProblem | null;
  label: string | null;
}

export type SignInOutcome =
  | { outcome: "signed_in"; subject: string; expires_at: string }
  | { outcome: "save_failed"; subject: string; expires_at: string }
  | { outcome: "in_progress" }
  | { outcome: "not_corporate" }
  | { outcome: "daemon_unavailable" }
  | { outcome: "daemon_error" }
  | { outcome: "issuer_rejected" }
  | { outcome: "expired" }
  | { outcome: "invalid_token" }
  | { outcome: "different_subject" }
  | { outcome: "credential_rejected" }
  | { outcome: "port_unavailable" }
  | { outcome: "browser_unavailable" }
  | { outcome: "cancelled" }
  | { outcome: "timed_out" };

export type SwitchOutcome =
  | { outcome: "restarting"; attached: boolean }
  | { outcome: "live_sessions"; count: number }
  | { outcome: "pending_connect" }
  | { outcome: "unavailable" }
  | { outcome: "save_failed" };

export type SignOutOutcome =
  | { outcome: "signed_out" }
  | { outcome: "signed_out_not_owned" }
  | { outcome: "in_progress" }
  | { outcome: "failed" };

export type CorporateTokenEvent =
  { kind: "updated"; subject: string; expires_at: string } | { kind: "rejected" };

export interface CorporatePort {
  status(): Promise<CorporateStatus>;
  signIn(): Promise<SignInOutcome>;
  signOut(): Promise<SignOutOutcome>;
  switchWorkspace(mode: WorkspaceMode): Promise<SwitchOutcome>;
  subscribeStatus(onStatus: (status: CorporateStatus) => void): Promise<() => void>;
  subscribeToken(onEvent: (event: CorporateTokenEvent) => void): Promise<() => void>;
}
