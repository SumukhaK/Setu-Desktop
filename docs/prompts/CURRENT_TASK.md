# Builder prompt · DT-16 · Corporate recovery and end states

You are the builder for one ticket in `SumukhaK/Setu-Desktop`. Do this ticket only, open one PR, then stop.

## 0. Read first (in this order, nothing else)

1. `docs/CODEBASE_MEMORY.md` (AD-1 to AD-15, especially AD-2, AD-5, AD-9 and AD-11).
2. `docs/TDD_TICKETS.md` §5 "DT-16" (and the UK-03 note in it), §3 P10/P11/P13/P22, §2.4 J4 denials table.
3. `docs/JOURNEYS.md` J4 (Corporate denials), J5 (Reconnect) and P10, P11, P13, P22.
4. `docs/SCREENS.md` D06 and D07.
5. Setu-SDK v1.1.0 `API_SPEC.md` §2.3 (error table) and §5.3 (session cap): https://github.com/SumukhaK/Setu/blob/v1.1.0/API_SPEC.md
6. The v1.1.0 source the facts below came from: `core/internal/engine/errors.go` (`deniedError`), `core/internal/engine/relay.go` (grant and revocation checks), `core/internal/daemon/daemon.go` (error table).
7. The code you'll use or change: `src-tauri/src/commands/{session.rs,corporate.rs}`, `src-tauri/src/app/mod.rs`, `src-tauri/tests/{session_commands.rs,device_commands.rs,corporate_commands.rs,e2e_real_daemon.rs}`, `src/features/{pair,devices,session,corporate}/*`, `src/app/WorkspacePage.tsx`, `src/App.tsx`.

**Facts this ticket relies on (verified by the architect on 2026-12-12 against `develop` and a live SDK v1.1.0 corporate relay + daemon):**

- Corporate `session.connect {device_id}` answers seen live: no identity token → `-32010` denied; a device the policy does not grant this user → `-32017` no_grant; a granted device that is offline → `-32011` unavailable; a granted online device → `SessionInfo`; the device revoked by the admin → `-32014`; the **user** revoked → `-32014` (same code, and `devices.presence` also answers `-32014`).
- From the source: the relay's refusal reason maps `"revoked"` → `-32014`, any reason containing `expired` → `-32016`, `no grant` → `-32017`, any other reason containing `token` → `-32015`, anything else → `-32010`. **`-32018` blocked is never returned to a desktop in v1.1.0**: a device whose MDM disallows debugging emits a local `blocked` event and never registers, so the desktop sees it as offline (`-32011`). Map `-32018` anyway, because it is in the table.
- `commands::session::{connect_with_code, connect_with_device}` today map only `BadCode`, `Unavailable`, `Cancelled` (code) and `NotPaired`, `Revoked`, `Unavailable`, `Cancelled` (device); every other code becomes `failed { code }`. `rpc::SetuError` already has `Denied`, `TokenInvalid`, `TokenExpired`, `NoGrant`, `Blocked`.
- UK-03 already shows the Solo end states (`peer_closed` with reason, `session_expired`, abnormal `session_down`) in `features/session/EndedNotice.tsx`, with a manual **Reconnect** that calls `DevicesPort.connect`. A Reconnect is a fresh `session.connect`, which presents the current identity token again; nothing retries on its own.
- DT-14 starts the corporate daemon with `--label <saved Solo label, else computer name>` inline in `app/mod.rs` (not unit-testable), and corporate hides Settings, so a corporate user cannot see or change that label today.
- v1.1.0 exposes **no authoritative session deadline**. The token's `expires_at` (shown as "Signed in as … until …") is a credential expiry, not a session deadline.
- The corporate admin API (`setu relay --admin 127.0.0.1:<port> --admin-token <t>`) answers `POST /v1/revoke {"device":…}` / `{"user":…}` and `POST /v1/unrevoke` with `{ok, persisted, sessions_killed}`.

## 1. Goal

Give every corporate denial and end state a clear sentence and one recovery path: credential problems route to **Sign in via SSO**, grant and revocation problems tell the user to contact their administrator, the corporate session cap says it was the organization's limit, and nothing ever retries on its own. Show the user the label phones see for this computer. Solo copy stays as it is.

Out of scope:

- Corporate sign-out, a live-session revocation banner (no new event exists), auto-reconnect, a T−5 countdown, editing the label in corporate (Settings stays hidden; D10 managed Settings is not this ticket).
- DT-17 packaging, the SDK v1.1.1 asks (`peer_user`, session `expires_at`).

## 2. Files (change only these)

```
src-tauri/src/commands/session.rs          ConnectOutcome gains denied, token_invalid, token_expired, no_grant, blocked; one shared mapper
src-tauri/src/commands/corporate.rs        corporate_config(); CorporateStatus.label
src-tauri/src/app/mod.rs                   use corporate_config(); pass the label into status
src-tauri/tests/session_commands.rs        code-path mapping
src-tauri/tests/device_commands.rs         device-path mapping
src-tauri/tests/corporate_commands.rs      corporate_config --label, status label
src-tauri/tests/e2e_real_daemon.rs         no_grant and revoked against the real corporate relay
src/features/pair/pairPort.ts              ConnectOutcome mirror + Solo copy for the new variants
src/features/corporate/endStates.ts        pure: (outcome | end reason, mode) → { message, action }
src/features/corporate/RecoveryPanel.tsx   message + optional "Sign in via SSO" button
src/features/corporate/corporatePort.ts    CorporateStatus.label
src/features/devices/DeviceDetail.tsx      render connect errors through RecoveryPanel
src/features/devices/CorporateDirectory.tsx  pass onSignIn through
src/app/DevicesPage.tsx                    pass onSignIn through
src/features/session/EndedNotice.tsx       corporate session-cap copy; Reconnect errors through RecoveryPanel
src/app/WorkspacePage.tsx                  pass mode/onSignIn to EndedNotice; corporate label line
src/App.tsx                                pass signIn + mode down
src/features/corporate/endStates.test.ts   new
src/features/corporate/RecoveryPanel.test.tsx  new
src/features/session/EndedNotice.test.tsx  corporate cases
src/features/devices/DeviceDetail.test.tsx corporate denial cases
src/App.test.tsx                           P13 no countdown, label line
```

Don't touch anything else: no `docs/`, no CI, no Tauri capabilities, no `tauri.conf.json`, no dependency. Say in the PR if any other file is unavoidable.

## 3. Decisions (fixed by the architect; do not reinterpret)

### 3.1 Native connect outcomes

- Add to `ConnectOutcome` (serde tag `outcome`, snake_case): `denied` (`-32010`), `token_invalid` (`-32015`), `token_expired` (`-32016`), `no_grant` (`-32017`), `blocked` (`-32018`). Keep every existing variant and its meaning.
- Replace the two `match` tails with one `fn connect_error(error: SetuError) -> ConnectOutcome` used by both `connect_with_code` and `connect_with_device` (it also covers `BadCode`, `NotPaired`, `Revoked`, `Unavailable`, `Cancelled`). Map by `SetuError` variant (AD-2), never by message text. Unknown codes stay `failed { code }`. No error text crosses.
- Solo cannot produce the new codes in practice; mapping them in the shared function is still correct and is simpler than two mappers.

### 3.2 Corporate label (P22 desktop half)

- Move the inline corporate `DaemonConfig` construction from `app/mod.rs` into `pub fn corporate_config(daemon_path: PathBuf, profile: &CorporateProfile, saved_label: Option<String>, computer_name: Option<String>, identity_file: PathBuf) -> DaemonConfig` in `commands/corporate.rs`. Same fields as today: profile relay + pin, `label = saved_label.or(computer_name)`, `proxy: None`, `adb_path: None`, `CorporateFlags { identity_file, policy_file }`. `app/mod.rs` calls it; behaviour is unchanged.
- Add `label: Option<String>` to `CorporateStatus` (the label the corporate daemon was started with; `None` in Solo). It is not a secret. Mirror it in `corporatePort.ts`.
- Workspace page, corporate only, under the signed-in line: **Phones see this computer as “<label>” (unverified).** Omit the line when `label` is `null`. Do not add an edit control.

### 3.3 Recovery copy and actions

`endStates.ts` exports `recoveryOf(outcome: ConnectOutcome, mode: WorkspaceMode): { message: string; action: "sign_in" | null } | null` (`null` for `connected`/`cancelled`). Corporate copy:

| Outcome | Message | Action |
| --- | --- | --- |
| `denied` | Sign in with your organization to connect. | `sign_in` |
| `token_invalid` | Your corporate token is invalid. Sign in via SSO to recover. | `sign_in` |
| `token_expired` | Your corporate session expired. Sign in via SSO to resume. | `sign_in` |
| `no_grant` | Your organization doesn't grant you this device. Contact your administrator. | none |
| `revoked` | Access was revoked by your organization. Contact your administrator. | none |
| `blocked` | This device's management policy disallows debugging. | none |
| `unavailable` | The phone is offline or can't be reached. | none |

Every other outcome uses today's `connectMessage` text with no action. In Solo, `recoveryOf` returns today's `connectMessage` text for every outcome (add plain Solo sentences for the five new variants in `pairPort.ts`'s `outcomeMessage`; they are not expected in Solo) and never an action.

- `RecoveryPanel({ recovery, onSignIn })` renders the message in a `role="alert"` `.notice` and, when `action === "sign_in"` and `onSignIn` is given, a **Sign in via SSO** button that calls `onSignIn()` once per click. It never retries the connect; after signing in the user presses Connect or Reconnect again.
- `DeviceDetail` renders connect failures through `RecoveryPanel` (it gets `mode` and an optional `onSignIn`); Solo output must be byte-for-byte the same text as today.
- `EndedNotice` gets `mode` and an optional `onSignIn`. In corporate, `session_expired` reads **Your organization's session time limit was reached.** (Solo keeps "The session time limit was reached."). `peer_closed` and abnormal copy are unchanged in both modes. A failed **Reconnect** shows its outcome through `RecoveryPanel` (so a `token_expired` Reconnect offers SSO). Still one click, no auto-retry, and the notice still hides once the device is live again.
- `App.tsx` passes its existing `signIn` callback and `mode` down. `onSignIn` is `undefined` in Solo.

### 3.4 P13 (no countdown)

- No component renders a countdown, a "minutes left" warning, or schedules a timer from `signed_in.expires_at`. Add a test proving that a corporate status whose `expires_at` is 2 minutes away shows only the existing "Signed in as … until …" line and no warning, before and after advancing fake timers by 5 minutes.

### 3.5 Boundaries

- AD-1: `commands/` never imports Tauri. AD-2: map by code/variant. AD-5/AD-11: no daemon message text, token or `token_id` crosses the bridge. AD-9: only `platform/tauri.ts` imports `@tauri-apps/api` (no change expected there).

## 4. TDD: write these tests first, see them fail, then implement

- **`tests/session_commands.rs`** (FakeDaemon, code path): `-32010` → `denied`, `-32015` → `token_invalid`, `-32016` → `token_expired`, `-32017` → `no_grant`, `-32018` → `blocked`; existing `bad_code`/`unavailable`/`cancelled` cases still pass; an unknown `-32099` → `failed { code: -32099 }`; serialized JSON never contains the daemon `message`.
- **`tests/device_commands.rs`** (device path): the same five plus `-32014` → `revoked` and `-32012` → `not_paired`.
- **`tests/corporate_commands.rs`**: `corporate_config` puts `--label <saved>` in `to_args()` when a label is saved, the computer name otherwise, and no `--label` when both are `None`; relay/pin/identity/policy flags unchanged; `CorporateStatus` serializes `label`.
- **`tests/e2e_real_daemon.rs`** (extend the DT-15 corporate presence setup, or a new test with the same skip rule): start the relay with `--admin 127.0.0.1:<free port> --admin-token <random>`; with `genadb-testidp init … --grant alice:dev-A --grant bob:` (so no one is granted `dev-B`), signed in as `alice`: `connect_with_device("dev-B")` → `no_grant`; with `dev-A` offline → `unavailable`; bring `dev-A` online → `connected` (then `session.stop`); `POST /v1/revoke {"device":"dev-A"}` → `connect_with_device("dev-A")` → `revoked`. Build the admin bearer header from parts; do not commit a literal credential-looking URL.
- **`src/features/corporate/endStates.test.ts`**: every row of the §3.3 table in corporate; Solo returns today's text and never an action for all outcomes; `connected`/`cancelled` → `null`.
- **`src/features/corporate/RecoveryPanel.test.tsx`**: SSO button only for `sign_in` with a handler; one call per click; no button in Solo.
- **`src/features/devices/DeviceDetail.test.tsx`**: corporate `token_expired` shows the SSO button and calling it does not call `connect` again; corporate `no_grant` shows the admin copy and no button; the existing Solo assertions still pass unchanged.
- **`src/features/session/EndedNotice.test.tsx`**: corporate `session_expired` copy; Solo copy unchanged; a corporate Reconnect that returns `token_expired` shows the SSO button; no automatic second `reconnect` call (fake timers, advance 60 s).
- **`src/App.test.tsx`**: P13 as in §3.4; corporate label line present with a label and absent without; Solo shows no label line.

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

If you have the SDK binaries, also run (otherwise CI `e2e-linux` is the evidence):

```
$env:SETU_E2E_BIN_DIR="<dir with setu, setu-daemon, genadb-testidp>"
cargo test --test e2e_real_daemon -- --nocapture
```

All three CI jobs (`gates-linux`, `gates-windows`, `e2e-linux`) must be green on the PR head. `tests/corporate_commands.rs` has a known intermittent failure in `stopping_after_an_attached_switch_leaves_the_daemon_reachable` and the sign-in tests (tracked as UK-07); if one of those fails on a run, re-run once and say so in the PR, but never weaken or skip them.

Don't use any of these: `#[allow(...)]`, `unwrap()` outside tests, `eslint-disable`, `@ts-ignore` / `@ts-expect-error`, `any`, non-null `!`, inline styles. If a gate fails for a reason you can't fix in code, stop and report the exact error.

**Manual check** (optional; name the OS or say why skipped): against the e2e-style corporate relay, connect to an ungranted id and a revoked device from Devices and screenshot both messages; let a token expire and screenshot the SSO button on Connect.

## 6. Karpathy pillars (enforced at review)

1. **Think before coding.** The PR opens with `## Assumptions & Trade-offs`: one shared connect mapper for both paths, why `-32018` is mapped though v1.1.0 never sends it, that recovery never retries on its own, and that the label is shown read-only.
2. **Simplicity first.** One pure mapping module, one small component, no new state library or context. Keep new files under ~150 lines.
3. **Surgical changes.** Touch only §2. Branch from latest **`develop`** as `feature/DT-16-corporate-recovery`, with atomic commits:
   - `test(desktop): …` red (Rust, e2e, UI)
   - `feat(desktop): …` green
4. **Goal-driven TDD.** Commit the failing tests first. Paste the red excerpt, green gate output and CI links into the PR. List every existing test you had to change and why.

## 7. PR and hard stop

Open one PR **against `develop`** titled `feat(desktop): DT-16 corporate recovery and end states`, with this body:

```
Ticket: DT-16 (docs/TDD_TICKETS.md §5) · JOURNEYS P10 (desktop half), P11, P13, P22 (desktop half) · SCREENS D06, D07

## Assumptions & Trade-offs
- …

## What changed
- one line per file

## Test evidence
- red, green, CI links, counts, manual check (OS, screenshots) or why it was skipped, changed existing tests

## Out of scope (left for later tickets)
- corporate sign-out, live-session revocation banner, editing the corporate label (D10), DT-17 packaging
```

Then stop immediately. Don't start DT-17, don't edit `docs/`, and don't merge.
