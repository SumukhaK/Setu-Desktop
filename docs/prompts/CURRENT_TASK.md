# Builder prompt · DT-13 · This Computer's Audit Log

You are the builder for one ticket in `SumukhaK/Setu-Desktop`. Do this ticket only, open one PR, then stop.

## 0. Read first (in this order, nothing else)

1. `docs/CODEBASE_MEMORY.md` (interfaces, AD-1 to AD-15).
2. `docs/TDD_TICKETS.md` §5 "DT-13" (including its 2026-12-05 note) and §3 row P15.
3. `docs/JOURNEYS.md` J6 "This Computer's Audit Log" paragraphs and row P15; `docs/SCREENS.md` row D08.
4. Setu-SDK v1.1.0 `API_SPEC.md` §2 (`audit.report`, `audit.verify`, `-32021`), §3.2 (report JSON) and §3.3 (chain status): https://github.com/SumukhaK/Setu/blob/v1.1.0/API_SPEC.md
5. The prototype (visual reference only, never app code):
   - `prototype.js`: `auditPage()`, `auditIntegrity()`, `reportDialog()`, and the `report`, `inbox` and `shield` paths in the icon table at the top
   - `styles.css`: `.table-wrap`, `table`, `th, td`, `th`, `.audit-anchor`, `.audit-events`, `.audit-anchor select`, `.audit-anchor label`, and the `select` rules
6. Existing code you'll use or extend:
   - `src-tauri/src/commands/diagnostics.rs` (the pattern to copy: timeout, `NotReady`, `Failed{code}`, redaction)
   - `src-tauri/src/rpc/errors.rs` (`SetuError::AuditDisabled` is `-32021`; check codes there, never guess)
   - `src-tauri/src/log/redact.rs`, `src-tauri/src/app/mod.rs`
   - `src-tauri/tests/e2e_real_daemon.rs` (its skip rule and `ChildGuard`)
   - `src/features/diagnostics/*` (page, port and `sequence` pattern), `src/app/QuitConfirm.tsx` (dialog pattern), `src/app/Shell.tsx`, `src/app/Icon.tsx`, `src/App.tsx`, `src/platform/tauri.ts`, `src/main.tsx`, `src/styles/app.css`

**Facts this ticket relies on (read by the reviewer in the v1.1.0 source, `core/internal/daemon/daemon.go`, `core/pkg/genadb/audit/anchor.go`, `core/internal/daemon/cmd.go`):**
- `audit.verify` takes no params. With audit off it returns `-32021 audit_disabled`. Otherwise it returns `ChainStatus {valid, records, broken_at?, problem?, last_hash?, unchained?, first_seq?, starts_at_genesis, anchor?, warnings?}`. A log it cannot read comes back as a JSON-RPC error, not a status.
- `anchor` is `verified`, `unverified` (anchor present, key unavailable; a warning says so), `invalid` (forged, edited or unreadable anchor; `valid` is then `false`) or `none` (no anchor file).
- `audit.report {format, since?, until?, include_events?}`: params are decoded strictly (an unknown key is `-32602`). `since`/`until` must be RFC 3339, else `-32602`. JSON returns `{format:"json", report: Report}`; CSV and HTML return `{format, content: string}`. Audit off → `-32021`.
- The daemon's `--audit` default is `auto`, which means **corporate only**. `DaemonConfig::to_args` passes no `--audit`, so a Solo daemon started by this app has audit **off**: in Solo the page shows the disabled state. That's expected; don't add an audit flag to `DaemonConfig` (that's a product decision for later).

## 1. Goal

An **Audit log** page in the rail (D08, P15) that leads with the integrity of this computer's local audit log, then a short summary of what the log covers, then **Export report** (JSON, CSV or HTML, optional date range) saved to the user's Downloads folder.
- Rust calls `audit.verify` and `audit.report`, decides the integrity badge, and writes the export file. The page only lays out what Rust returns.
- **A read error never shows Verified** (P15). Only `valid == true` and `anchor == "verified"` is Verified.
- Warnings, the broken record index and the problem text stay visible whenever the SDK returns them.

Out of scope:
- A save-as file picker (no `tauri-plugin-dialog`; see AD-15 below).
- Turning audit on for Solo, an anchor-key file setting, `audit rotate`, webhooks.
- Corporate workspaces (DT-14+), the phone's audit view, UK-05.
- Any change to Diagnostics or Settings.

## 2. Files (create or change only these)

```
src-tauri/src/commands/audit.rs            Integrity, ChainView, AuditSummary, AuditOutcome, audit_status(); ReportFormat, ExportOutcome, export_report()
src-tauri/src/commands/mod.rs              pub mod audit; re-exports
src-tauri/tests/audit_commands.rs          FakeDaemon tests (§4)
src-tauri/tests/e2e_real_daemon.rs         + one real-daemon audit test (§4)
src-tauri/src/app/mod.rs                   + commands audit_status, audit_export
src/features/audit/auditPort.ts            TS mirrors, AuditPort
src/features/audit/auditText.ts            integrity copy, outcome copy (+ .test.ts)
src/features/audit/AuditPage.tsx           anchor card, summary, export dialog (+ .test.tsx)
src/app/Icon.tsx                           + "report", "inbox", "shield" icons (prototype paths)
src/app/Shell.tsx (+ Shell.test.tsx)       Page += "audit" (icon "report", label "Audit log")
src/App.tsx, src/App.test.tsx              optional auditPort, + rail item and page
src/platform/tauri.ts                      + tauriAuditPort
src/main.tsx                               pass auditPort
src/styles/app.css                         port the rules listed in §0 step 5 that app.css doesn't have yet
```

Don't touch:
- `rpc/`, `events/`, `adb/`, `log/`, `daemon/`, `store/`
- the other `commands/*`
- `Cargo.toml`, `capabilities/`, `tauri.conf.json`
- `src/state/`, or the other feature folders
- `docs/`, `README.md`, the prototype, or CI

Add no crate and no npm package.

## 3. Contract to implement (decided by the architect; do not reinterpret)

**AD-15 (new, record it in the PR description):** exports are written by Rust to the OS Downloads folder (`app.path().download_dir()`), named `setu-audit-<unix seconds>[-tampered].<json|csv|html>`, created with `create_new` (on a clash add `-1`…`-9`, then give up as `SaveFailed`). No file picker until a ticket adds the dialog plugin. The page shows the saved path.

**Status (`commands/audit.rs`).**

```rust
#[derive(Clone, Copy, Serialize, PartialEq, Debug)] #[serde(rename_all = "snake_case")]
pub enum Integrity { Verified, Unverified, Tampered }

#[derive(Clone, Serialize, PartialEq, Debug)]
pub struct ChainView {
    pub integrity: Integrity,
    pub anchor: String,              // "verified" | "unverified" | "invalid" | "none" | "" (absent)
    pub records: u64,
    pub broken_at: Option<u64>,      // only when > 0
    pub problem: Option<String>,     // redacted, only when non-empty
    pub warnings: Vec<String>,       // each redacted
}

#[derive(Clone, Serialize, PartialEq, Debug)]
pub struct SessionRow { pub device: String, pub transport: String, pub start: String, pub end: String, pub end_reason: String }   // "" when absent

#[derive(Clone, Serialize, PartialEq, Debug)]
pub struct AuditSummary {
    pub records: u64, pub sessions: u64, pub operations: u64, pub denials: u64,
    pub first_event: Option<String>, pub last_event: Option<String>,
    pub recent: Vec<SessionRow>,     // the last 20 of report.sessions, newest first
}

#[derive(Clone, Serialize, PartialEq, Debug)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum AuditOutcome {
    Status { chain: ChainView, summary: Option<AuditSummary> },
    Disabled,                        // -32021
    NotReady,                        // no Ready client
    TimedOut,                        // audit.verify took over 30 s
    Failed { code: Option<i64> },    // any other error, or a result that isn't an object
}

pub fn integrity_of(chain: &serde_json::Value) -> Integrity;
pub async fn audit_status(client: Option<RpcClient>) -> AuditOutcome;
```

- `integrity_of`: `valid == false` (strictly the boolean `false`) or `anchor == "invalid"` → `Tampered`. Else `valid == true` and `anchor == "verified"` → `Verified`. Anything else (missing fields, `none`, `unverified`, wrong types) → `Unverified`.
- `audit_status` calls `audit.verify` (no params) under a 30 s timeout. On `Status` it then calls `audit.report {"format":"json"}` (no other keys) under its own 30 s timeout. If the report fails in any way, return `Status` with `summary: None`. Never fail the status because of the report.
- Missing numbers read as `0`, missing strings as `""`. Redact `problem` and each `warnings` entry with `redact()`. Device ids are not redacted (same as DT-08).

**Export.**

```rust
#[derive(Clone, Copy, Deserialize, PartialEq, Debug)] #[serde(rename_all = "lowercase")]
pub enum ReportFormat { Json, Csv, Html }

#[derive(Deserialize)]
pub struct ExportInput { pub format: ReportFormat, pub since: String, pub until: String }   // "" or "YYYY-MM-DD"

#[derive(Clone, Serialize, PartialEq, Debug)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum ExportOutcome {
    Saved { path: String, tampered: bool },
    InvalidDates,                    // a bad date, or since after until; nothing is sent
    Disabled, NotReady, TimedOut,
    Failed { code: Option<i64> },
    SaveFailed,
}

pub async fn export_report(client: Option<RpcClient>, dir: &Path, input: &ExportInput, now_unix: u64) -> ExportOutcome;
```

1. Validate the dates by hand (no chrono): trimmed, empty or exactly `YYYY-MM-DD` with month 1–12 and a day valid for that month (leap years included). `since` becomes `YYYY-MM-DDT00:00:00Z`, `until` becomes `YYYY-MM-DDT23:59:59Z`. If both are set and `since > until` (string compare works) → `InvalidDates`.
2. No client → `NotReady`.
3. `audit.verify` (30 s). `-32021` → `Disabled`. Any other error is **not** fatal: `tampered` is `false`. A status whose `integrity_of` is `Tampered` sets `tampered: true`.
4. `audit.report {format, since?, until?}` (60 s; send `since`/`until` only when set; never send `include_events`). `-32021` → `Disabled`, timeout → `TimedOut`, other error → `Failed{code}`.
5. Bytes to write: JSON → `serde_json::to_vec_pretty(&result["report"])`; CSV/HTML → `result["content"]` as a string. A missing field → `Failed{code: None}`.
6. Write to `dir` as in AD-15. Any IO error → `SaveFailed`. `path` is the full path, `display()`-ed.

**Shell (`app/mod.rs`).**
- `#[tauri::command] async fn audit_status(..) -> AuditOutcome`: client = the current `Ready.client` (as `diagnostics_run` does).
- `#[tauri::command] async fn audit_export(input: ExportInput, ..) -> ExportOutcome`: `dir` = `app.path().download_dir()`; if that fails → `SaveFailed`. `now_unix` from `SystemTime`.
- No other shell change.

**UI.**

- `auditPort.ts`: mirror `ChainView`, `AuditSummary`, `SessionRow`, `AuditOutcome`, `ExportInput { format: "json"|"csv"|"html"; since: string; until: string }` and `ExportOutcome` (snake_case fields). `AuditPort { status(): Promise<AuditOutcome>; export(input: ExportInput): Promise<ExportOutcome> }`. `tauriAuditPort.export` calls `invoke("audit_export", { input })`.
- `auditText.ts`:
  - `integrityView(integrity)` → `[label, tone, body]`, copied from the prototype:
    - verified → "Verified", "good", "The hash chain and signed anchor verified."
    - unverified → "Unverified", "warning", "The hash chain can be valid while the anchor or its verification key is unavailable."
    - tampered → "Tampered", "critical", "An invalid chain or anchor was detected. Preserve the files and contact your security team before relying on this report."
  - `statusProblem(outcome)` for the non-`status` outcomes (each shown with the **Unverified** badge, never Verified):
    - disabled → "Audit is off for this workspace."
    - not_ready → "The Setu service isn't ready. Try again when it is."
    - timed_out → "Verification took too long. Try again."
    - failed → "Couldn't verify the audit log. Try again."
  - `exportText(outcome)`:
    - saved → "Report saved to {path}." plus, when `tampered`, " The log failed verification, so the file name is marked tampered."
    - invalid_dates → "Enter dates as YYYY-MM-DD, with the start on or before the end."
    - disabled → "Audit is off for this workspace, so there's nothing to export."
    - not_ready → "The Setu service isn't ready. Try again when it is."
    - timed_out → "The report took too long. Try again."
    - failed → "Couldn't create the report. Try again."
    - save_failed → "Couldn't save the report to Downloads. Try again."
- `AuditPage` (props `{ port: AuditPort }`):
  - **Heading:** `<header className="page-heading">` with `<h1 tabIndex={-1}>This computer's audit log</h1>`, the subtitle "Local daemon records · Central SIEM or webhook handles organization-wide aggregation", and an **Export report** button (`button primary`, icon `inbox`) on the right, as the prototype lays it out. The button is disabled while loading and when the outcome is `disabled`.
  - **Loading:** on mount (deferred through a microtask, the existing pattern), `port.status()`. While loading, `<p className="notice" role="status">Reading the local audit log…</p>`. A rejected promise counts as `failed`.
  - **Anchor card:** `<section className="card standard-card audit-anchor">` with `<h2>` "Anchor status" (icon `shield`) and the badge from `integrityView` (`status` outcomes) or **Unverified** (all others). Body: `integrityView`'s text, or `statusProblem` for non-status outcomes. Then, when present: "First broken record: {broken_at}." (`muted`), `problem` in `notice warning`, and every warning as a `<ul>` item. A **Check again** button re-runs `status()`.
  - **Summary card** (only when `summary` is present): `<section className="card standard-card audit-events">` with `<h2>Coverage</h2>`, a `<dl>` of Records, Sessions, Operations, Denials, First record and Last record (`<time dateTime>`; "—" when absent), then a table (`.table-wrap` > `table`) with columns Start (UTC), Device ID, Transport, End reason, one row per `recent` entry, or one row "No sessions recorded." Show "Operation-level" next to Operations when `operations > 0`, else "Session-level only".
  - **Export dialog:** an `alertdialog`-free `role="dialog"` in the `QuitConfirm` pattern (focus the format `<select>`, Escape closes), title "Export local audit report", a **Report format** select (JSON, CSV, HTML), **From** and **To** `<input type="date">` (optional), and **Save to Downloads** (`button primary`) + **Cancel**. While exporting, the button is disabled and reads "Saving…". `invalid_dates` keeps the dialog open, marks both date inputs `aria-invalid` and shows the text in `<p className="error-message" role="alert">`. Any other outcome closes the dialog and shows `exportText` under the heading: `saved` in `<p role="status">` (plus `notice warning` styling when `tampered`), everything else in `<p className="notice warning" role="alert">`. A rejected export → "Couldn't reach the Setu service. Try again." as an alert.
  - **Late results** after unmount are ignored (the `sequence` pattern).
- `Icon`: add `report`, `inbox`, `shield` with the prototype's paths.
- `Shell`: `Page` gains `"audit"`, `navItems.audit = { label: "Audit log", icon: "report" }`.
- `App`: optional `auditPort`; `items` order is Workspace, Devices, **Audit log**, Diagnostics, Settings (as in the prototype); render `AuditPage`. `main.tsx` passes `tauriAuditPort`.
- CSS: port the listed prototype rules verbatim, apart from formatting. No inline styles.

## 4. TDD: write these tests first, see them fail, then implement

- **`tests/audit_commands.rs`** (FakeDaemon):
  - `integrity_of` table: `{valid:true, anchor:"verified"}` → Verified; `{valid:true, anchor:"unverified"}`, `{valid:true, anchor:"none"}`, `{valid:true}`, `{}`, `{valid:"true", anchor:"verified"}` → Unverified; `{valid:false, anchor:"verified"}`, `{valid:true, anchor:"invalid"}` → Tampered.
  - `audit_status(None)` → `NotReady`.
  - `-32021` from `audit.verify` → `Disabled`; `-32603` → `Failed{code: Some(-32603)}`; a non-object result → `Failed{code: None}`. None of these is ever `Verified`.
  - A tampered status keeps `broken_at`, `problem` and `warnings`; a `problem` holding a JWT-shaped string comes back redacted.
  - The report request is exactly `{"format":"json"}`. A report error still returns `Status` with `summary: None`. A report with 25 sessions gives 20 `recent` rows, newest first.
  - `export_report`: bad dates (`2026-13-01`, `2026-02-30`, `26-01-01`, since after until) → `InvalidDates` with zero requests; `2024-02-29` is accepted. The report request carries `since: "…T00:00:00Z"` and `until: "…T23:59:59Z"` and no other keys. JSON writes the pretty `report`; CSV writes `content` byte-for-byte. A tampered verify gives a `-tampered` file name and `tampered: true`; a failing verify still exports with `tampered: false`. A clash adds `-1`. A missing directory → `SaveFailed`. `-32021` on the report → `Disabled`.
- **`tests/e2e_real_daemon.rs`** (+1 test, same skip rule): spawn `setu-daemon --listen 127.0.0.1:0 --state <tempdir> --relay 127.0.0.1:9 --audit on` directly, parse its ready line with `daemon::parse`, connect with `connect_authenticated`, and assert:
  - `audit_status` → `Status` with `Verified`;
  - read `<state>/audit-anchor.key`, delete it → `Unverified` with at least one warning; write the same bytes back → `Verified` again;
  - then overwrite `<state>/audit.anchor` with `{"version":1}` (the key is present, so the MAC check fails) → `Tampered`;
  - `export_report` (CSV) into a tempdir saves a file whose first line is the §3.2 CSV header.
  - Kill the daemon at the end (`ChildGuard`). The whole test is under a `timeout`. If the real daemon behaves differently from these facts, report what it did in the PR instead of bending the assertions.
- **`auditText.test.ts`:** every `integrityView`, `statusProblem` and `exportText` branch.
- **`AuditPage.test.tsx`:**
  - loading, then each integrity shows its badge and text; `broken_at`, `problem` and warnings are visible
  - every non-status outcome and a rejected `status()` show **Unverified**, never Verified
  - the summary renders totals and rows; no summary renders no Coverage card
  - Export: the dialog focuses the format select; Escape and Cancel close it without calling `export`; **Save to Downloads** calls `export` once with `{format, since, until}` as typed; `invalid_dates` keeps it open and marks the dates; `saved` shows the path; `tampered` shows the extra sentence
  - **Export report** is disabled when audit is off
  - a late result after unmount doesn't throw or update
- **`Shell.test.tsx` / `App.test.tsx`:** the Audit log rail item appears only with an `auditPort`, between Devices and Diagnostics. Clicking it focuses the `h1` and calls `status` once.

## 5. Gates (all must pass before you push)

From the repo root:

```
npm ci
npm run typecheck && npm run lint && npm run format:check && npm test && npm run build
```

From `src-tauri/`:

```
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

All three CI jobs (`gates-linux`, `gates-windows`, `e2e-linux`) must be green on the PR head; `e2e-linux` must show the new audit test **ran** (not skipped) in its `--nocapture` output.

Don't use any of these:
- `#[allow(...)]`
- `unwrap()` outside tests
- `eslint-disable`
- `@ts-ignore` or `@ts-expect-error`
- `any`
- non-null `!`
- inline styles

**Manual check** (name the OS): `npm run tauri dev` with a real `setu-daemon` v1.1.0.
1. Solo as started by the app: the page shows **Unverified** with "Audit is off for this workspace." and Export is disabled.
2. Quit Setu. Start `setu-daemon --audit on` by hand on the same Solo state dir, or point `SETU_DAEMON_PATH` at a one-line wrapper script that adds `--audit on`; reopen Setu. The page shows **Verified**. Export JSON, CSV and HTML; open each file from Downloads.
3. Delete `audit-anchor.key` in the state dir and press **Check again**: **Unverified** with the key warning.

Attach screenshots of each step.

## 6. Architecture and Karpathy pillars (enforced at review)

- **Rust/React separation.** Rust decides integrity, validates dates and writes the file. The page lays out values and messages (AD-1, AD-9).
- **P15.** No path from an error, a timeout, a disabled log or a missing field to **Verified**.
- **AD-5/AD-11.** Only the typed views cross the bridge. No raw report JSON reaches the page; `problem` and warnings are redacted; `user` and `token_id` from the report never cross.

1. **Think before coding.** The PR description opens with `## Assumptions & Trade-offs`. It must cover:
   - why the integrity rule lives in Rust and how each error maps to Unverified
   - AD-15: why Downloads without a picker, and how name clashes are handled
   - why Solo shows "Audit is off" with the current daemon flags
2. **Simplicity first.** Two commands, one page, one dialog. No live event tail, no paging, no charts, no file picker.
3. **Surgical changes.** Touch only the files in §2. Branch from latest `main` as `feature/DT-13-audit-log`, with atomic commits:
   - `test(desktop): …` red
   - `feat(desktop): …` green
4. **Goal-driven TDD.** Commit the failing tests first. Paste into the PR:
   - the red excerpt
   - the green gate output
   - the CI links (and the e2e audit test's output line)
   - the manual check

## 7. PR and hard stop

Open one PR against `main` titled `feat(desktop): DT-13 audit log`, with this body:

```
Ticket: DT-13 (docs/TDD_TICKETS.md §5) · Acceptance: P15 (verified, unverified, tampered; warnings visible; a read error never shows Verified) · SCREENS D08

## Assumptions & Trade-offs
- …

## What changed
- one line per file

## Test evidence
- red, green, CI links, manual check (OS, screenshots)

## Out of scope (left for later tickets)
- file picker, Solo audit toggle, anchor-key setting, rotate, corporate (DT-14+), UK-05
```

Then stop. Don't start another ticket, don't merge, and don't edit `docs/`.
