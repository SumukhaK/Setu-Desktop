export type SettingsField = "label" | "relay" | "relay_pin" | "proxy";

export type Problem = "format" | "too_long" | "needs_wss" | "has_credentials";

export interface SettingsView {
  label: string;
  relay: string;
  relay_pin: string;
  proxy: string;
  default_label: string | null;
  default_relay: string | null;
}

export interface SettingsInput {
  label: string;
  relay: string;
  relay_pin: string;
  proxy: string;
}

export type ApplyOutcome =
  | { outcome: "applied" }
  | { outcome: "relaunching" }
  | { outcome: "saved_for_next_start" }
  | { outcome: "saved_not_owned" }
  | { outcome: "invalid"; field: SettingsField; problem: Problem }
  | { outcome: "save_failed" };

export interface SettingsPort {
  get(): Promise<SettingsView>;
  apply(input: SettingsInput): Promise<ApplyOutcome>;
  /** Corporate: the computer name is the only value the user can change. */
  applyLabel(label: string): Promise<ApplyOutcome>;
}
