import { useCallback, useEffect, useRef, useState } from "react";

import { fieldError, outcomeText } from "./settingsText";
import type {
  ApplyOutcome,
  Problem,
  SettingsField,
  SettingsPort,
  SettingsView,
} from "./settingsPort";

interface FieldError {
  field: SettingsField;
  problem: Problem;
}

export function SettingsPage({
  port,
  liveDeviceIds,
  managed = null,
}: {
  port: SettingsPort;
  liveDeviceIds: string[];
  /** Set in Corporate, where the organization owns the connection values. */
  managed?: { org: string | null; relay: string | null } | null;
}) {
  const [loading, setLoading] = useState(true);
  const [loadError, setLoadError] = useState(false);
  const [view, setView] = useState<SettingsView | null>(null);
  const [label, setLabel] = useState("");
  const [relay, setRelay] = useState("");
  const [relayPin, setRelayPin] = useState("");
  const [proxy, setProxy] = useState("");
  const [relayCa, setRelayCa] = useState("");
  const [audit, setAudit] = useState(false);
  const [applying, setApplying] = useState(false);
  const [confirming, setConfirming] = useState(false);
  const [fieldErrorState, setFieldErrorState] = useState<FieldError | null>(null);
  const [outcome, setOutcome] = useState<ApplyOutcome | null>(null);
  const [applyError, setApplyError] = useState<string | null>(null);
  const sequence = useRef(0);
  const labelRef = useRef<HTMLInputElement>(null);
  const relayRef = useRef<HTMLInputElement>(null);
  const pinRef = useRef<HTMLInputElement>(null);
  const proxyRef = useRef<HTMLInputElement>(null);
  const caRef = useRef<HTMLInputElement>(null);
  const cancelRef = useRef<HTMLButtonElement>(null);

  const load = useCallback(async () => {
    const current = ++sequence.current;
    setLoading(true);
    setLoadError(false);
    try {
      const next = await port.get();
      if (current !== sequence.current) {
        return;
      }
      setView(next);
      setLabel(next.label);
      setRelay(next.relay);
      setRelayPin(next.relay_pin);
      setProxy(next.proxy);
      setRelayCa(next.relay_ca);
      setAudit(next.audit);
    } catch {
      if (current === sequence.current) {
        setLoadError(true);
      }
    } finally {
      if (current === sequence.current) {
        setLoading(false);
      }
    }
  }, [port]);

  useEffect(() => {
    let active = true;
    void Promise.resolve().then(() => {
      if (active) {
        void load();
      }
    });
    return () => {
      active = false;
      sequence.current += 1;
    };
  }, [load]);

  useEffect(() => {
    if (!confirming) {
      return;
    }
    cancelRef.current?.focus();
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        setConfirming(false);
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => {
      window.removeEventListener("keydown", onKeyDown);
    };
  }, [confirming]);

  const clearFieldError = () => {
    setFieldErrorState(null);
    setOutcome(null);
    setApplyError(null);
  };

  async function apply() {
    const current = ++sequence.current;
    setConfirming(false);
    setApplying(true);
    setFieldErrorState(null);
    setOutcome(null);
    setApplyError(null);
    try {
      const result =
        managed === null
          ? await port.apply({ label, relay, relay_pin: relayPin, proxy, relay_ca: relayCa, audit })
          : await port.applyLabel(label);
      if (current !== sequence.current) {
        return;
      }
      if (result.outcome === "invalid") {
        setFieldErrorState({ field: result.field, problem: result.problem });
        const target = {
          label: labelRef,
          relay: relayRef,
          relay_pin: pinRef,
          relay_ca: caRef,
          proxy: proxyRef,
        }[result.field];
        target.current?.focus();
        return;
      }
      setOutcome(result);
    } catch {
      if (current === sequence.current) {
        setApplyError("Couldn't reach the Setu service. Try again.");
      }
    } finally {
      if (current === sequence.current) {
        setApplying(false);
      }
    }
  }

  async function browse() {
    try {
      const path = await port.pickRelayCa();
      if (path !== null) {
        setRelayCa(path);
        clearFieldError();
      }
    } catch {
      setApplyError("Couldn't open the file picker. Enter the path instead.");
    }
  }

  const requestApply = () => {
    if (liveDeviceIds.length === 0) {
      void apply();
      return;
    }
    setConfirming(true);
  };

  const relayHint = view?.default_relay
    ? "Use the administrator's WSS/WS URL or a TCP host:port. Leave empty to use the built-in relay."
    : "Use the administrator's WSS/WS URL or a TCP host:port.";
  const errorCopy =
    fieldErrorState === null ? null : fieldError(fieldErrorState.field, fieldErrorState.problem);

  const describedBy = (field: SettingsField, hint: string): string =>
    fieldErrorState?.field === field ? `${hint} setting-error` : hint;

  return (
    <>
      <header className="page-heading">
        <div>
          <h1 tabIndex={-1}>Settings</h1>
          <p>Local service startup configuration</p>
        </div>
      </header>
      {loading && (
        <p className="notice" role="status">
          Loading settings…
        </p>
      )}
      {loadError && !loading && (
        <>
          <p className="notice warning" role="alert">
            Couldn't reach the Setu service. Try again.
          </p>
          <button
            type="button"
            className="button secondary"
            onClick={() => {
              void load();
            }}
          >
            Try again
          </button>
        </>
      )}
      {view !== null && !loading && !loadError && (
        <section className="card standard-card">
          <h2>{managed === null ? "Relay and proxy" : "This computer"}</h2>
          <form
            noValidate
            onSubmit={(event) => {
              event.preventDefault();
              requestApply();
            }}
          >
            <label htmlFor="setting-label">Computer name</label>
            <input
              ref={labelRef}
              id="setting-label"
              name="label"
              type="text"
              value={label}
              maxLength={64}
              autoComplete="off"
              placeholder={view.default_label ?? ""}
              aria-invalid={fieldErrorState?.field === "label" ? true : undefined}
              aria-describedby={describedBy("label", "label-hint")}
              onChange={(event) => {
                setLabel(event.target.value);
                clearFieldError();
              }}
            />
            <p id="label-hint" className="hint">
              Sent as --label at startup. The phone shows it under{" "}
              <strong>Connected as (unverified)</strong>.
            </p>

            {managed === null && (
              <>
                <label htmlFor="setting-relay">Custom relay URL</label>
                <input
                  ref={relayRef}
                  id="setting-relay"
                  name="relay"
                  type="text"
                  value={relay}
                  autoComplete="off"
                  placeholder={view.default_relay ?? "wss://relay.example.test"}
                  aria-invalid={fieldErrorState?.field === "relay" ? true : undefined}
                  aria-describedby={describedBy("relay", "relay-hint")}
                  onChange={(event) => {
                    setRelay(event.target.value);
                    clearFieldError();
                  }}
                />
                <p id="relay-hint" className="hint">
                  {relayHint}
                </p>

                <label htmlFor="setting-pin">Relay certificate pin</label>
                <input
                  ref={pinRef}
                  id="setting-pin"
                  name="pin"
                  type="text"
                  value={relayPin}
                  autoComplete="off"
                  spellCheck={false}
                  aria-invalid={fieldErrorState?.field === "relay_pin" ? true : undefined}
                  aria-describedby={describedBy("relay_pin", "pin-hint")}
                  onChange={(event) => {
                    setRelayPin(event.target.value);
                    clearFieldError();
                  }}
                />
                <p id="pin-hint" className="hint">
                  SHA-256 of the leaf certificate DER, 64 hexadecimal digits with optional colon
                  separators. Normal TLS certificate validation still applies.
                </p>

                <label htmlFor="setting-relay-ca">Relay CA certificate</label>
                <div className="field-row">
                  <input
                    ref={caRef}
                    id="setting-relay-ca"
                    name="relay_ca"
                    type="text"
                    value={relayCa}
                    autoComplete="off"
                    spellCheck={false}
                    aria-invalid={fieldErrorState?.field === "relay_ca" ? true : undefined}
                    aria-describedby={describedBy("relay_ca", "ca-hint")}
                    onChange={(event) => {
                      setRelayCa(event.target.value);
                      clearFieldError();
                    }}
                  />
                  <button
                    type="button"
                    className="button secondary"
                    onClick={() => {
                      void browse();
                    }}
                  >
                    Browse…
                  </button>
                </div>
                <p id="ca-hint" className="hint">
                  PEM file, only for a wss relay whose certificate comes from a private certificate
                  authority. Leave empty for a publicly trusted relay.
                </p>

                <label htmlFor="setting-proxy">Corporate HTTP proxy</label>
                <input
                  ref={proxyRef}
                  id="setting-proxy"
                  name="proxy"
                  type="text"
                  value={proxy}
                  autoComplete="off"
                  placeholder="http://proxy.example.test:8080"
                  aria-invalid={fieldErrorState?.field === "proxy" ? true : undefined}
                  aria-describedby={describedBy("proxy", "proxy-hint")}
                  onChange={(event) => {
                    setProxy(event.target.value);
                    clearFieldError();
                  }}
                />
                <p id="proxy-hint" className="hint">
                  HTTP CONNECT proxy for ws and wss relays. Leave empty to use HTTPS_PROXY. User
                  names and passwords aren't supported.
                </p>

                <label className="check-row">
                  <input
                    type="checkbox"
                    checked={audit}
                    aria-describedby="audit-hint"
                    onChange={(event) => {
                      setAudit(event.target.checked);
                      clearFieldError();
                    }}
                  />
                  Keep an audit log on this computer
                </label>
                <p id="audit-hint" className="hint">
                  Records when ADB uses a phone through Setu, in a local log that shows if it was
                  changed later. Read and export it on the Audit log page.
                </p>
              </>
            )}

            {errorCopy !== null && (
              <p id="setting-error" className="error-message" role="alert">
                {errorCopy}
              </p>
            )}

            <div className="button-row">
              <button
                type="submit"
                className="button primary"
                disabled={applying || outcome?.outcome === "relaunching"}
              >
                {applying ? "Applying…" : "Apply and restart"}
              </button>
            </div>
          </form>
          {outcome !== null && outcome.outcome !== "save_failed" && (
            <p role="status">{outcomeText(outcome)}</p>
          )}
          {(outcome?.outcome === "save_failed" || applyError !== null) && (
            <p className="notice warning" role="alert">
              {applyError ?? (outcome === null ? "" : outcomeText(outcome))}
            </p>
          )}
        </section>
      )}
      {managed !== null && (
        <section className="card standard-card">
          <h2>Managed by your organization</h2>
          <dl className="detail-list">
            <div>
              <dt>Organization</dt>
              <dd>{managed.org ?? "Your organization"}</dd>
            </div>
            <div>
              <dt>Relay</dt>
              <dd>{managed.relay ?? "Managed relay"}</dd>
            </div>
          </dl>
          <p className="hint">
            Your IT administrator sets the relay, its certificate pin and the sign-in service.
          </p>
        </section>
      )}
      {confirming && (
        <div
          role="alertdialog"
          aria-labelledby="settings-restart-title"
          aria-describedby="settings-restart-body"
          className="dialog"
        >
          <div className="dialog-head">
            <h2 id="settings-restart-title">Restart the Setu service?</h2>
          </div>
          <div className="dialog-body">
            <div id="settings-restart-body">
              <p>{`${String(liveDeviceIds.length)} live session${
                liveDeviceIds.length === 1 ? "" : "s"
              } will end:`}</p>
              <ul>
                {liveDeviceIds.map((id) => (
                  <li key={id}>{id}</li>
                ))}
              </ul>
            </div>
            <div className="dialog-actions">
              <button
                type="button"
                className="button primary danger"
                onClick={() => {
                  void apply();
                }}
              >
                Restart and apply
              </button>
              <button
                ref={cancelRef}
                type="button"
                className="button quiet"
                onClick={() => {
                  setConfirming(false);
                }}
              >
                Cancel
              </button>
            </div>
          </div>
        </div>
      )}
    </>
  );
}
