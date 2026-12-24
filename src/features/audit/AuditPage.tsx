import { useCallback, useEffect, useRef, useState } from "react";

import { Icon } from "../../app/Icon";
import type { AuditOutcome, AuditPort, ExportOutcome, ReportFormat } from "./auditPort";
import { exportText, integrityView, statusProblem } from "./auditText";

export function AuditPage({ port }: { port: AuditPort }) {
  const [loading, setLoading] = useState(true);
  const [outcome, setOutcome] = useState<AuditOutcome | null>(null);
  const [dialogOpen, setDialogOpen] = useState(false);
  const [format, setFormat] = useState<ReportFormat>("json");
  const [since, setSince] = useState("");
  const [until, setUntil] = useState("");
  const [exporting, setExporting] = useState(false);
  const [exportOutcome, setExportOutcome] = useState<ExportOutcome | null>(null);
  const [exportError, setExportError] = useState<string | null>(null);
  const [dateError, setDateError] = useState(false);
  const statusSequence = useRef(0);
  const exportSequence = useRef(0);
  const formatRef = useRef<HTMLSelectElement>(null);

  const load = useCallback(async () => {
    const current = ++statusSequence.current;
    setLoading(true);
    setOutcome(null);
    try {
      const next = await port.status();
      if (current === statusSequence.current) {
        setOutcome(next);
      }
    } catch {
      if (current === statusSequence.current) {
        setOutcome({ outcome: "failed", code: null });
      }
    } finally {
      if (current === statusSequence.current) {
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
      statusSequence.current += 1;
      exportSequence.current += 1;
    };
  }, [load]);

  useEffect(() => {
    if (!dialogOpen) {
      return;
    }
    formatRef.current?.focus();
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        setDialogOpen(false);
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => {
      window.removeEventListener("keydown", onKeyDown);
    };
  }, [dialogOpen]);

  async function save(chooseFolder: boolean) {
    const current = ++exportSequence.current;
    setExporting(true);
    setDateError(false);
    setExportOutcome(null);
    setExportError(null);
    try {
      const result = await port.export({ format, since, until }, chooseFolder);
      if (current !== exportSequence.current) {
        return;
      }
      if (result.outcome === "invalid_dates") {
        setDateError(true);
        return;
      }
      if (result.outcome === "cancelled") {
        return;
      }
      setDialogOpen(false);
      setExportOutcome(result);
    } catch {
      if (current === exportSequence.current) {
        setDialogOpen(false);
        setExportError("Couldn't reach the Setu service. Try again.");
      }
    } finally {
      if (current === exportSequence.current) {
        setExporting(false);
      }
    }
  }

  const disabled = outcome?.outcome === "disabled";
  const status = outcome?.outcome === "status" ? outcome : null;
  const integrity = status?.chain.integrity ?? "unverified";
  const view = integrityView(integrity);
  const body =
    outcome === null ? "" : outcome.outcome === "status" ? view[2] : statusProblem(outcome);

  const saved = exportOutcome?.outcome === "saved" ? exportOutcome : null;
  const exportErrorCopy =
    exportError ??
    (exportOutcome !== null && exportOutcome.outcome !== "saved"
      ? exportText(exportOutcome)
      : null);

  return (
    <>
      <header className="page-heading">
        <div>
          <h1 tabIndex={-1}>This computer's audit log</h1>
          <p>
            Local daemon records · Central SIEM or webhook handles organization-wide aggregation
          </p>
        </div>
        <div className="button-row">
          <button
            type="button"
            className="button primary"
            disabled={loading || disabled}
            onClick={() => {
              setExportOutcome(null);
              setExportError(null);
              setDateError(false);
              setDialogOpen(true);
            }}
          >
            <Icon name="inbox" />
            Export report
          </button>
        </div>
      </header>

      {saved !== null && (
        <p className={saved.tampered ? "notice warning" : undefined} role="status">
          {exportText(saved)}
        </p>
      )}
      {exportErrorCopy !== null && (
        <p className="notice warning" role="alert">
          {exportErrorCopy}
        </p>
      )}

      {loading && (
        <p className="notice" role="status">
          Reading the local audit log…
        </p>
      )}

      {!loading && outcome !== null && (
        <section className="card standard-card audit-anchor">
          <div className="section-header">
            <h2>
              <Icon name="shield" size={20} /> Anchor status
            </h2>
            <span className={`status ${view[1]}`}>
              <span aria-hidden="true" />
              {view[0]}
            </span>
          </div>
          <p>{body}</p>
          {status !== null && status.chain.broken_at !== null && (
            <p className="muted">{`First broken record: ${String(status.chain.broken_at)}.`}</p>
          )}
          {status !== null && status.chain.problem !== null && (
            <p className="notice warning">{status.chain.problem}</p>
          )}
          {status !== null && status.chain.warnings.length > 0 && (
            <ul>
              {status.chain.warnings.map((warning, index) => (
                <li key={`warning-${String(index)}`}>{warning}</li>
              ))}
            </ul>
          )}
          <button
            type="button"
            className="button secondary"
            onClick={() => {
              void load();
            }}
          >
            Check again
          </button>
        </section>
      )}

      {status !== null && status.summary !== null && (
        <section className="card standard-card audit-events">
          <h2>Coverage</h2>
          <dl className="detail-list">
            <div>
              <dt>Records</dt>
              <dd>{status.summary.records}</dd>
            </div>
            <div>
              <dt>Sessions</dt>
              <dd>{status.summary.sessions}</dd>
            </div>
            <div>
              <dt>Operations</dt>
              <dd>
                {status.summary.operations}{" "}
                {status.summary.operations > 0 ? (
                  <span>Operation-level</span>
                ) : (
                  <span>Session-level only</span>
                )}
              </dd>
            </div>
            <div>
              <dt>Denials</dt>
              <dd>{status.summary.denials}</dd>
            </div>
            <div>
              <dt>First record</dt>
              <dd>
                {status.summary.first_event === null ? (
                  "—"
                ) : (
                  <time dateTime={status.summary.first_event}>{status.summary.first_event}</time>
                )}
              </dd>
            </div>
            <div>
              <dt>Last record</dt>
              <dd>
                {status.summary.last_event === null ? (
                  "—"
                ) : (
                  <time dateTime={status.summary.last_event}>{status.summary.last_event}</time>
                )}
              </dd>
            </div>
          </dl>
          <div className="table-wrap">
            <table>
              <thead>
                <tr>
                  <th scope="col">Start (UTC)</th>
                  <th scope="col">Device ID</th>
                  <th scope="col">Transport</th>
                  <th scope="col">End reason</th>
                </tr>
              </thead>
              <tbody>
                {status.summary.recent.length === 0 ? (
                  <tr>
                    <td colSpan={4}>No sessions recorded.</td>
                  </tr>
                ) : (
                  status.summary.recent.map((row, index) => (
                    <tr key={`${row.device}-${String(index)}`}>
                      <td>
                        {row.start === "" ? "—" : <time dateTime={row.start}>{row.start}</time>}
                      </td>
                      <td>{row.device}</td>
                      <td>{row.transport}</td>
                      <td>{row.end_reason}</td>
                    </tr>
                  ))
                )}
              </tbody>
            </table>
          </div>
        </section>
      )}

      {dialogOpen && (
        <div
          role="dialog"
          aria-labelledby="export-audit-title"
          className="dialog"
          aria-modal="true"
        >
          <div className="dialog-head">
            <h2 id="export-audit-title">Export local audit report</h2>
          </div>
          <div className="dialog-body">
            <label htmlFor="report-format">Report format</label>
            <select
              ref={formatRef}
              id="report-format"
              value={format}
              onChange={(event) => {
                setFormat(event.target.value as ReportFormat);
              }}
            >
              <option value="json">JSON</option>
              <option value="csv">CSV</option>
              <option value="html">HTML</option>
            </select>
            <label htmlFor="report-since">From</label>
            <input
              id="report-since"
              type="date"
              value={since}
              aria-invalid={dateError ? true : undefined}
              onChange={(event) => {
                setSince(event.target.value);
              }}
            />
            <label htmlFor="report-until">To</label>
            <input
              id="report-until"
              type="date"
              value={until}
              aria-invalid={dateError ? true : undefined}
              onChange={(event) => {
                setUntil(event.target.value);
              }}
            />
            {dateError && (
              <p className="error-message" role="alert">
                {exportText({ outcome: "invalid_dates" })}
              </p>
            )}
            <div className="dialog-actions">
              <button
                type="button"
                className="button primary"
                disabled={exporting}
                onClick={() => {
                  void save(false);
                }}
              >
                {exporting ? "Saving…" : "Save to Downloads"}
              </button>
              <button
                type="button"
                className="button secondary"
                disabled={exporting}
                onClick={() => {
                  void save(true);
                }}
              >
                Choose folder…
              </button>
              <button
                type="button"
                className="button quiet"
                onClick={() => {
                  setDialogOpen(false);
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
