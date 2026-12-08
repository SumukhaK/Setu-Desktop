import { Icon } from "../../app/Icon";
import type { SwitchOutcome, WorkspaceMode } from "./corporatePort";

function switchMessage(outcome: SwitchOutcome | null): string | null {
  switch (outcome?.outcome) {
    case undefined:
      return null;
    case "restarting":
      return "Restarting Setu…";
    case "live_sessions":
      return "End your live sessions before switching workspaces.";
    case "pending_connect":
      return "Cancel the pending request before switching workspaces.";
    case "unavailable":
    case "save_failed":
      return "Couldn't switch workspaces. Try again.";
  }
}

export function WorkspaceSwitch({
  current,
  configured,
  org,
  busy,
  outcome,
  onSelect,
  onClose,
}: {
  current: WorkspaceMode;
  configured: boolean;
  org: string | null;
  busy: boolean;
  outcome: SwitchOutcome | null;
  onSelect: (mode: WorkspaceMode) => void;
  onClose: () => void;
}) {
  const restarting = outcome?.outcome === "restarting";
  const disabled = busy || restarting;
  const message = switchMessage(outcome);
  return (
    <div role="dialog" aria-modal="true" aria-labelledby="switch-title" className="dialog">
      <div className="dialog-head">
        <h2 id="switch-title">Switch workspace</h2>
      </div>
      <div className="dialog-body">
        <div className="workspace-options">
          <button
            type="button"
            className="scenario-option"
            disabled={disabled}
            aria-current={current === "solo" ? "true" : undefined}
            onClick={() => {
              onSelect("solo");
            }}
          >
            <span className="row-glyph blue">
              <Icon name="laptop" size={19} />
            </span>
            <span>
              <strong>Solo</strong>
              <small>Local pairing without an account.</small>
            </span>
            <Icon name="down" size={15} />
          </button>
          <button
            type="button"
            className="scenario-option"
            disabled={disabled || !configured}
            aria-disabled={disabled || !configured}
            aria-current={current === "corporate" ? "true" : undefined}
            onClick={() => {
              if (configured) {
                onSelect("corporate");
              }
            }}
          >
            <span className="row-glyph blue">
              <Icon name="shield" size={19} />
            </span>
            <span>
              <strong>Corporate</strong>
              <small>
                {configured
                  ? `${org ?? "Your organization"} · Browser SSO and policy-managed device access.`
                  : "Ask your IT administrator for a corporate profile."}
              </small>
            </span>
            <Icon name="down" size={15} />
          </button>
        </div>
        {message !== null && (
          <p role={restarting ? "status" : "alert"} className="notice">
            {message}
          </p>
        )}
        <div className="dialog-actions">
          <button type="button" className="button secondary" onClick={onClose}>
            Cancel
          </button>
        </div>
      </div>
    </div>
  );
}
