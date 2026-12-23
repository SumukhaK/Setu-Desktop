export type SettingsField = "label" | "relay" | "relay_pin" | "relay_ca" | "proxy";

export type Problem = "format" | "too_long" | "needs_wss" | "has_credentials" | "unreadable";

export interface SettingsView {
  label: string;
  relay: string;
  relay_pin: string;
  proxy: string;
  relay_ca: string;
  audit: boolean;
  default_label: string | null;
  default_relay: string | null;
}

export interface SettingsInput {
  label: string;
  relay: string;
  relay_pin: string;
  proxy: string;
  relay_ca: string;
  audit: boolean;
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
  /** Native file picker; null when it was closed without a choice. */
  pickRelayCa(): Promise<string | null>;
  /** Corporate: the computer name is the only value the user can change. */
  applyLabel(label: string): Promise<ApplyOutcome>;
}
