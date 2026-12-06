# Builder prompt · UK-05 · Small review nits (DT-10, DT-11, DT-12, DT-13)

You are the builder for one ticket in `SumukhaK/Setu-Desktop`. Do this ticket only, open one PR, then stop.

## 0. Read first (in this order, nothing else)

1. `docs/CODEBASE_MEMORY.md`.
2. `docs/TDD_TICKETS.md` §5a "UK-05", and the review notes under DT-10, DT-11, DT-12 and DT-13 in §5.
3. `docs/SCREENS.md` row D05 (the pairing-port hint) and row D08 (audit page).
4. The prototype `styles.css`: the `.detail-list` rules (lines with `.detail-list`, `.detail-list > div`, `dt`, `dd`, and `.standard-card .detail-list`). Visual reference only.
5. The code you'll change:
   - `src-tauri/src/log/redact.rs` (and its `mod tests`)
   - `src/features/pair-adb/PairAdbDialog.tsx` (+ its test)
   - `src/features/settings/SettingsPage.tsx`
   - `src/features/audit/AuditPage.tsx` (+ its test)
   - `src-tauri/src/commands/audit.rs`, `src-tauri/tests/audit_commands.rs`
   - `src/styles/app.css`

## 1. Goal

Fix seven small review nits from DT-10 to DT-13. No new feature, no behaviour change beyond what is listed.

## 2. Files (change only these)

```
src-tauri/src/log/redact.rs                rule order (+ unit tests)
src/features/pair-adb/PairAdbDialog.tsx    port hint (+ PairAdbDialog.test.tsx)
src/features/settings/SettingsPage.tsx     remove the UTF-8 BOM only
src/features/audit/AuditPage.tsx           Coverage list markup, export result position, warning keys (+ AuditPage.test.tsx)
src-tauri/src/commands/audit.rs            remove a partly written export (+ tests/audit_commands.rs)
src/styles/app.css                         port the prototype .detail-list rules
```

Don't touch anything else: no `docs/`, CI, `Cargo.toml`, `package.json`, other features or commands. Add no crate and no npm package.

## 3. The nits (decided by the architect; do not reinterpret)

1. **Redact order (DT-11 nit).** `redact()` today runs pairing codes → 6-digit runs → JSON values → URL userinfo → JWTs, so a JWT whose signature holds a 6-digit run is cut up before the JWT rule sees it (`eyJa.eyJb.abc123456xyz` → `[redacted-jwt]******xyz`-style leftovers). New order: **URL userinfo → JWTs → pairing codes → 6-digit runs → JSON values.** Change only the order inside `redact()`; the rule functions stay as they are.
2. **Pairing-port hint (DT-10 nit).** Under the **Port (optional)** input in `PairAdbDialog`, add `<p id="pair-adb-port-hint" className="hint">Leave empty to let the phone find it.</p>` and give the input `aria-describedby="pair-adb-port-hint"`. The copy is from JOURNEYS (Android 11+ debugger pairing) and SCREENS D05.
3. **BOM (DT-12 nit).** `SettingsPage.tsx` starts with the bytes `EF BB BF`. Remove those three bytes and nothing else (no reformatting).
4. **Coverage layout (DT-13 nit).** The Coverage `<dl>` renders as one stacked column. Give it `className="detail-list"` and wrap each `<dt>`/`<dd>` pair in a `<div>` (valid HTML for `dl`). Port the prototype's `.detail-list`, `.detail-list > div`, `.detail-list > div:last-child`, `.detail-list dt`, `.detail-list dd` and `.standard-card .detail-list` rules into `app.css` verbatim apart from formatting. Keep the "Operation-level" / "Session-level only" text in the Operations `dd`.
5. **Export result position (DT-13 nit).** Move the "Report saved…" status and the export alert so they render directly **after** `<header className="page-heading">` and **before** the loading notice and the anchor card, as the DT-13 contract said ("shows `exportText` under the heading"). Same elements, roles and classes as today; only their position changes.
6. **Warning keys (DT-13 nit).** Key the warning `<li>` items by index (`` key={`warning-${String(index)}`} ``), so two identical warnings both render without a React key warning.
7. **Partial export file (DT-13 nit).** In `write_export`, when `write_all` (or a final `flush`/`sync_all`, if you add one) fails after `create_new` succeeded, remove that file with `std::fs::remove_file` (ignore its error) before returning `SaveFailed`. No other change to AD-15 naming or clash handling.

## 4. TDD: write these tests first, see them fail, then implement

- **`redact.rs` unit tests:**
  - `eyJa.eyJb.abc123456xyz` → exactly `[redacted-jwt]` (assert the whole output, no trailing characters).
  - `https://user:pass@host/x` built from parts in the test (GitGuardian flags literal `user:pass@host` strings: build it with `format!`), still redacted as before.
  - The existing tests stay green unchanged. If an existing test asserted the old buggy output, say so in the PR and update only that assertion.
- **`PairAdbDialog.test.tsx`:** the port input has an accessible description "Leave empty to let the phone find it." (`toHaveAccessibleDescription`).
- **`AuditPage.test.tsx`:**
  - The Coverage card's `dl` has class `detail-list`, and each term sits in a `div` with its value (`Records` → `812`).
  - After a `saved` export, the status line comes before the "Anchor status" heading in document order (`compareDocumentPosition`).
  - Two identical warnings both render (`getAllByText(...).length === 2`) with no React key warning (spy on `console.error`).
- **`tests/audit_commands.rs`:** add a test where the write fails after the file is created, and assert no `setu-audit-*` file is left in the directory. If a write failure after `create_new` can't be forced portably, unit-test a small helper inside `audit.rs` instead (for example `fn write_new(path, bytes) -> io::Result<()>` that removes the file on error, exercised with a writer that fails), and say in the PR which you chose.
- **BOM:** no test; show `head -c 3 src/features/settings/SettingsPage.tsx | od -c` before and after in the PR.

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

All three CI jobs (`gates-linux`, `gates-windows`, `e2e-linux`) must be green on the PR head.

Don't use any of these: `#[allow(...)]`, `unwrap()` outside tests, `eslint-disable`, `@ts-ignore` / `@ts-expect-error`, `any`, non-null `!`, inline styles.

**Manual check** (name the OS): `npm run tauri dev`. Screenshot the Audit log page with the two-column Coverage list (a daemon started with `--audit on`, as in the DT-13 PR), and the ADB pairing dialog showing the port hint (with `VITE_SETU_ADB_PAIR=1`).

## 6. Karpathy pillars (enforced at review)

1. **Think before coding.** The PR description opens with `## Assumptions & Trade-offs` (for example: why the new redact order is safe for the JSON rule, and how you forced the write failure).
2. **Simplicity first.** Seven small fixes, nothing else.
3. **Surgical changes.** Touch only the files in §2. Branch from latest `main` as `feature/UK-05-review-nits`, with atomic commits:
   - `test(desktop): …` red
   - `fix(desktop): …` green
4. **Goal-driven TDD.** Commit the failing tests first. Paste the red excerpt, the green gate output, the CI links and the manual check into the PR.

## 7. PR and hard stop

Open one PR against `main` titled `fix(desktop): UK-05 review nits`, with this body:

```
Ticket: UK-05 (docs/TDD_TICKETS.md §5a) · Nits from DT-10 (#37), DT-11 (#39), DT-12 (#41), DT-13 (#44)

## Assumptions & Trade-offs
- …

## What changed
- one line per file

## Test evidence
- red, green, CI links, manual check (OS, screenshots), BOM before/after

## Out of scope (left for later tickets)
- DT-14 corporate sign-in and everything after it
```

Then stop. Don't start another ticket, don't merge, and don't edit `docs/`.
