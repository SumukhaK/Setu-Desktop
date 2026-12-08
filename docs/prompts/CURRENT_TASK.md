# Builder prompt · DT-14 · Corporate sign-in and token rotation

You are the builder for one ticket in `SumukhaK/Setu-Desktop`. Do this ticket only, open one PR, then stop.

## 0. Read first (in this order, nothing else)

1. `docs/CODEBASE_MEMORY.md` (AD-1 to AD-15, especially AD-5, AD-9 and AD-11).
2. `docs/TDD_TICKETS.md` §5 "DT-14", §3 P01/P11/P12/P22, §7 "Org token service" and the SDK v1.1.1 asks.
3. `docs/JOURNEYS.md` "Corporate desktop", the J4 denials table (the P12 row), and P01/P11/P12/P22.
4. `docs/SCREENS.md` D01, D06, D10 and "Prototype RPC boundary" (credentials stay native; the page's allowlist).
5. Setu-SDK v1.1.0 `API_SPEC.md` §1.1 (`SetToken`, `WatchIdentityFile`), §1.5 (`token_updated`, `error`), §2 startup flags, §2.1 (`auth.set_token`, `identity.public_key`), §2.3 (`-32015`/`-32016`): https://github.com/SumukhaK/Setu/blob/v1.1.0/API_SPEC.md
6. `core/cmd/genadb-testidp/main.go` at `v1.1.0`: `init`/`issue`, the `cnf.key` binding, `--key`, `--ttl` and `--rogue`.
7. The prototype (visual reference only): `workspace-picker`, `corporateSignIn()`, `ssoDialog()` and `corporateIssue()` in `prototype.js`; `.workspace-picker`, `.identity-card` and `.workspace-options` in `styles.css`.
8. The code you'll use: `src-tauri/src/daemon/{config,workspace,supervisor}.rs`, `src-tauri/src/app/{mod,status}.rs`, `src-tauri/src/commands/settings.rs`, `src-tauri/src/store/settings.rs`, `src-tauri/src/events/model.rs`, `src/App.tsx`, `src/app/{Shell,WorkspacePage}.tsx`, `src/platform/tauri.ts`, `src/state/sessionStore.ts`, `src/features/settings/*`.

## 1. Goal

Give Setu-Desktop a real corporate workspace: a provisioned profile, app-level SSO (Authorization Code + PKCE in the system browser), a Setu JWT bound to `identity.public_key`, and live token rotation through the daemon's identity file without restarting it or dropping sessions. A fresh install still opens Solo; nothing corporate appears until a profile exists.

## 2. Files (change only these)

```
src-tauri/src/identity/mod.rs              new module; pub use the public surface
src-tauri/src/identity/profile.rs          corporate profile load + validation
src-tauri/src/identity/oidc.rs             PKCE, authorize URL, loopback callback, code exchange
src-tauri/src/identity/issuer_client.rs    org token-service client
src-tauri/src/identity/token_file.rs       atomic 0600 write of the Setu JWT
src-tauri/src/identity/rotation.rs         refresh deadline + one refresh attempt
src-tauri/src/commands/corporate.rs        corporate_status / corporate_sign_in / workspace_switch
src-tauri/src/commands/settings.rs         import the shared relay validator (no behaviour change)
src-tauri/src/store/workspace.rs           persisted Solo|Corporate choice
src-tauri/src/daemon/config.rs             share the relay/pin validator (no new flags)
src-tauri/src/events/model.rs              token_updated + identity_rejected allowlist
src-tauri/src/app/mod.rs                   commands, startup mode, corporate supervisor, switch
src-tauri/src/lib.rs                       pub mod identity;
src-tauri/Cargo.toml                       reqwest, opener, sha2, getrandom, base64; fake-idp bin
src/features/corporate/corporatePort.ts    the typed UI port (no secrets)
src/features/corporate/SignIn.tsx          sign-in card and states
src/features/corporate/WorkspaceSwitch.tsx rail picker dialog
src/features/corporate/*.test.ts(x)        the UI tests
src/app/Shell.tsx                          the picker becomes a button
src/app/Shell.test.tsx                     picker button + dialog wiring
src/app/WorkspacePage.tsx                  corporate gate + mode subtitle
src/App.tsx                                active-mode state, gate, switch, Settings hidden in corporate
src/App.test.tsx                           gate + no-token DOM cases
src/main.tsx                               await the initial corporate status before the first render
src/state/sessionStore.ts                  add token_updated / identity_rejected to the union (ignored by the reducer)
src/platform/tauri.ts                      tauriCorporatePort
src/styles/app.css                         port the prototype workspace/identity styles
src-tauri/tests/corporate_commands.rs      fake OIDC/issuer + FakeDaemon integration
src-tauri/tests/e2e_real_daemon.rs         corporate rotation e2e
src-tauri/tests/support/fake_idp.rs        test-only fixture bin for the manual check
.github/workflows/ci.yml                   build genadb-testidp for e2e-linux
```

Don't touch anything else: no `docs/`, no other features, no Tauri capabilities, no `tauri.conf.json`, no npm package. Say in the PR if any other file is unavoidable.

## 3. Decisions (fixed by the architect; do not reinterpret)

### 3.1 Workspace choice and profile

- Persist the choice in `<app-data>/setu/desktop-workspace.json`: `{version:1, mode:"solo"|"corporate"}`. Missing or corrupt reads as Solo. Write it atomically, like `store/settings.rs`.
- Read the profile from `<app-data>/setu/corporate-profile.json`, or `SETU_CORP_PROFILE` (absolute path) when set. The app never writes this file; IT provisions it. Schema:

```json
{
  "version": 1,
  "org": "Northstar QA",
  "org_slug": "northstar-qa",
  "relay": "relay.northstar.example:7000",
  "relay_pin": "<leaf DER pin>",
  "policy_file": "C:\\ProgramData\\Setu\\policy.json",
  "oidc": {
    "authorization_endpoint": "https://idp.example.com/authorize",
    "token_endpoint": "https://idp.example.com/token",
    "client_id": "setu-desktop",
    "scopes": ["openid", "profile", "email"],
    "redirect_port": 45871
  },
  "token_service_url": "https://setu.example.com/v1/identity"
}
```

- Validate: `version == 1`; `org` non-empty (≤80 chars); `org_slug` through `Workspace::corporate`; `relay` through the shared relay validator (no userinfo); `relay_pin` non-empty (corporate requires a pin); `policy_file` absolute and readable; both endpoints and the token service URL absolute `https`, except `http` on `127.0.0.1`/`localhost` for the fixture; `client_id` non-empty; `scopes` non-empty, each without whitespace, `openid` present; `redirect_port` 1024..=65535. Unknown fields are allowed.
- Missing/invalid profile: the app stays Solo and the UI shows a safe notice ("Corporate configuration is missing or invalid. Ask your IT administrator."). Never start a corporate daemon from a partial profile.
- Startup: choose Corporate only when the persisted mode is `corporate` **and** the profile validates. Otherwise Solo, even if the persisted mode says corporate.
- Switching (command `workspace_switch`): refuse with `live_sessions { count }` when the active workspace has live sessions; otherwise persist the choice, stop the supervisor, return `restarting`, and restart the app after 500 ms (`app.restart()`; if that API is unavailable in this Tauri version, show "Quit and reopen Setu to finish switching" instead and say which you used in the PR).
- Corporate settings editing is out of scope (D10): hide the Settings page from the rail in corporate. Use the same `computer_name()` + saved Solo label resolution as today for `--label`.

### 3.2 Corporate daemon

- State dir: `Workspace::Corporate { org_slug }.state_dir(&app_data)`.
- Create `<state_dir>/identity.jwt` empty (0600 on Unix) when missing; a corporate daemon starts with an empty identity file and `identity.public_key` is readable before any token (prove it in the e2e).
- Start the corporate supervisor with `DaemonConfig { relay, relay_pin, label, adb_path, proxy: None, corporate: Some(CorporateFlags { identity_file, policy_file }) }`. The profile relay is authoritative; the Solo/`SETU_RELAY_URL` fallback never applies to corporate.
- Start the event hub against the corporate state dir, exactly as Solo does. Nicknames use the active workspace's state dir (`NicknameStore::new(&state_dir)`); the settings page stays Solo-only.
- On every `Ready` generation: if the identity file is non-empty, call `auth.set_token { token }` once to validate it. Success → record `{subject, token_id?, expires_at}`. `-32015`/`-32016` → `needs_sign_in` with the expiry copy and leave the file alone. Empty file → signed out. Cache the result per generation.

### 3.3 SSO flow

`corporate_sign_in` runs in Rust and is single-flight (a second call returns `in_progress`):

1. If the active mode is Solo or the profile is invalid → `not_corporate`.
2. Wait for the corporate daemon `Ready` (10 s) → `daemon_unavailable` on timeout/failure.
3. Call `identity.public_key` → `{public_key}` (native only; never from the page).
4. PKCE: 32 random bytes as the verifier (43-char base64url, no padding), `S256` challenge; 32 random bytes as `state`; a fresh `nonce`.
5. Bind `127.0.0.1:<redirect_port>` **before** opening the browser; a bind failure → `port_unavailable` (no random fallback: the redirect URI must match the registered one).
6. Open the authorization URL in the system browser with `opener`; a failure → `browser_unavailable`. Put the browser open behind a small trait/closure seam: the integration test replaces it with an HTTP client that requests the authorize URL and follows the 302 to the loopback callback, so CI never opens a browser. URL params: `response_type=code`, `client_id`, `redirect_uri=http://127.0.0.1:<port>/callback`, `scope` (space-joined), `state`, `nonce`, `code_challenge`, `code_challenge_method=S256`.
7. Accept one `GET /callback` for 5 minutes. Other paths get 404 and the listener keeps waiting. A wrong/missing `state` gets 400 and is ignored. A correct `state` with `error=access_denied` ends as `cancelled`; a correct `state` with `code` ends the listener. The reply is a tiny HTML page ("Sign-in received. You can close this tab and return to Setu."), `text/html; charset=utf-8`, `Cache-Control: no-store`, no scripts, no code/state in the body.
8. Exchange the code at `token_endpoint`: form-encoded, `grant_type=authorization_code`, `code`, `redirect_uri`, `client_id`, `code_verifier`, no client secret. Require `id_token`; keep `access_token` and `refresh_token` if present. Reject non-2xx, a malformed body or a missing `id_token` as `issuer_rejected`; never show or log the body.
9. Call `token_service_url`: `POST` JSON `{ "oidc_id_token", "oidc_access_token", "public_key" }` → `200 { "token": "<Setu JWT>" }`. Any other status/missing token → `issuer_rejected`.
10. Call `auth.set_token { token }` (native). On `-32015`/`-32016`/`-32010`: if the OIDC ID-token `sub` differs from the current subject and live sessions exist → `different_subject`; otherwise `credential_rejected`.
11. On success, atomically write the token to the identity file (temp in the same dir + rename; 0600 on Unix; a Windows note is fine). A write failure → `save_failed`, with the signed-in identity still reported (the daemon already accepted it).
12. Keep the OIDC refresh token in memory only; replace the previous one. Return `{ outcome:"signed_in", subject, expires_at }`.

HTTP timeouts are 15 s; cap response bodies at 64 KiB; disable redirects for both POSTs. Use `rustls` (no OpenSSL) and never log request/response bodies, authorization URLs, codes or tokens.

### 3.4 Rotation

- After sign-in, if the OIDC response has a refresh token, start one background task for the corporate workspace.
- Refresh 5 minutes before the Setu token's `expires_at`, never earlier than now. A missing/unparseable `expires_at` schedules nothing.
- On tick: OIDC `grant_type=refresh_token` → token service → `auth.set_token` → write the file. Replace a rotated refresh token in memory. On failure: retry once after 60 s, then set `needs_sign_in`, emit `corporate-status`, and stop.
- Cancel the task on sign-in again, workspace switch, or quit.
- Refresh tokens never persist, never cross the bridge, and never derive `Debug`. After a restart there is no refresh until the user signs in again; the identity file is still validated at startup. Say this in the PR trade-offs.

### 3.5 UI

- Rail picker (`Shell.tsx`): the existing static `.workspace-picker` becomes a button that opens `WorkspaceSwitch`. Subtitle: `<org> / Corporate policy` in corporate, `Solo / Solo mode` in Solo.
- `WorkspaceSwitch`: Solo and Corporate cards (prototype copy). Corporate is disabled when there is no valid profile, with "Ask your IT administrator for a corporate profile." With live sessions, refusing shows "End your live sessions before switching workspaces." On success, show "Restarting Setu…".
- `SignIn` card on the Workspace page when the mode is corporate and not signed in: "Sign in with your organization", the prototype explanation, and a **Sign in via SSO** button. States: starting/waiting for the browser (button disabled, "Waiting for your browser…"), signed in, cancelled ("Sign-in was cancelled."), failed ("Couldn't sign in. Try again."), `different_subject` ("Signed in as a different user. End current sessions to switch."), and `-32015`/`-32016` ("Your corporate session expired. Sign in via SSO to resume.").
- Signed in: keep the normal Workspace page; show "Signed in as `<subject>`" (and the expiry, local time) under the heading. A `token_updated` updates it in place, without a reload. When `needs_sign_in`, replace it with the expiry copy and the SSO button; `identity_rejected` uses "The new token was rejected. Sign in again." Any other sign-in outcome (`in_progress`, `not_corporate`, `port_unavailable`, `browser_unavailable`, `save_failed`) maps to "Couldn't sign in. Try again." with the button enabled (for `save_failed`, keep the signed-in identity and add "Signed in, but the token could not be saved; you may need to sign in again after restart.").
- In corporate, hide **Pair new device** (no pairing code in corporate) and show "Device access is managed by your organization." DT-15 adds the directory.
- Bootstrap the initial `corporate_status` once in `main.tsx` before the first render (a failed invoke falls back to Solo) so a corporate start never flashes the Solo shell. `App` takes the status and the corporate port as props, which keeps the tests synchronous.
- No token, OIDC token, refresh token, auth code or authorization URL in props, state, DOM, logs or test snapshots.
- `CorporatePort` surface: `status()`, `signIn()`, `switchWorkspace(mode)`, `subscribeStatus()` (the Tauri `corporate-status` event, payload = the same `CorporateStatus`) and `subscribeToken()` (filters `session-hub` for `type:"token_updated"`). Everything it returns is a plain, secret-free serde/TS struct.

### 3.6 Events

- Add `HubEvent::TokenUpdated { subject, token_id: Option<String>, expires_at }`; parse it **before** the branch that requires a non-empty `session` (the daemon omits `session`). Require a non-empty `subject` and `expires_at`; ignore anything else.
- Add `HubEvent::IdentityRejected` from a daemon `error` event only when `fields.source == "identity_file"`; it also has no `session`, so parse it in the same early branch and forward no reason text. The page shows the generic "The new token was rejected. Sign in again." copy.
- Update the AD-11 code comment and the existing test that currently asserts `token_updated` is ignored; that is the only existing assertion you may flip.
- TS: add both to the `HubEvent` union; `sessionStore.reduceEvent` ignores them; the corporate hook consumes `token_updated` from `session-hub` and updates the signed-in line. Native `corporate-status` events cover background failures (`needs_sign_in`) and startup validation.

### 3.7 Boundaries

- AD-1: `identity/` and `commands/` never import `tauri`; the `#[tauri::command]` wrappers live in `app/mod.rs`.
- AD-5: no `Debug` on anything holding a JWT, OIDC token, refresh token, code or verifier; every error string that reaches a log or the UI goes through `log::redact`. Never log HTTP bodies.
- AD-11: the page allowlist still excludes `auth.set_token` and `identity.public_key`; only Rust calls them. `token_updated`/`identity_rejected` are the only new page-visible events, and they carry no token.

## 4. TDD: write these tests first, see them fail, then implement

- **`identity/oidc.rs`**
  - PKCE matches RFC 7636 Appendix B (`verifier` → expected `S256` challenge).
  - The authorize URL carries exactly `response_type=code`, `client_id`, `redirect_uri` (`http://127.0.0.1:<port>/callback`), `scope`, `state`, `nonce`, `code_challenge`, `code_challenge_method=S256`.
  - Callback: correct state + code ends the listener; wrong state is ignored and the listener continues; `error=access_denied` → `cancelled`; timeout → `timed_out`; a non-`/callback` path gets 404.
  - Code exchange posts the six form fields and no client secret; non-2xx, malformed JSON and a missing `id_token` map to `issuer_rejected`.
- **`identity/issuer_client.rs`**
  - Posts exactly `{oidc_id_token, oidc_access_token, public_key}`; returns `token`; maps 400/500/malformed/missing token to `issuer_rejected`; follows no redirect.
- **`identity/token_file.rs`**
  - Replaces an existing token, leaves no temp file, and the final file is `0600` (Unix test; Windows note).
- **`identity/profile.rs`**
  - A valid profile parses; each invalid field is rejected (bad slug, empty pin, missing policy, non-loopback `http`, bad scopes, port 80); an unknown field is allowed.
- **`identity/rotation.rs`**
  - `next_refresh_at` is `expires_at − 5 min`, clamped to now when already inside the window; unparseable → `None`.
  - One refresh against a fake OIDC + fake issuer + FakeDaemon: `auth.set_token` is called, the file is written, no supervisor restart; a refresh failure sets `needs_sign_in`.
- **`events/model.rs`**
  - `token_updated` parses with and without `token_id`; malformed (missing subject/expires_at) is ignored; serializing it contains no token text; `identity_rejected` parses only when `source == "identity_file"` and carries no error string.
- **`tests/corporate_commands.rs`** (FakeDaemon + an in-process fake OIDC/issuer on loopback, with a fake browser that requests the authorize URL and follows the 302)
  - Sign-in success: `identity.public_key` is read, `auth.set_token` is called once, the identity file is written, the result is `signed_in { subject: "alice" }`, and the daemon generation does not change.
  - `-32015` / `-32016` from `auth.set_token` → `credential_rejected` (the UI maps it to the SSO copy).
  - A different OIDC `sub` with a live session → `different_subject`, and the old subject stays.
  - Empty identity file → signed out; a valid file → signed in; an expired file → `needs_sign_in`.
  - `workspace_switch` with live sessions returns `live_sessions`; with none it persists and returns `restarting`.
- **`tests/e2e_real_daemon.rs`** (skip unless `SETU_E2E_BIN_DIR` has `setu`, `setu-daemon` and `genadb-testidp`)
  - `genadb-testidp init --dir … --relay-id … --grant alice:dev-A`.
  - Start the real daemon in corporate mode with an empty identity file and that policy; `identity.public_key` returns the base64url key.
  - `genadb-testidp issue --sub alice --typ user --key <pub>` → `auth.set_token` returns subject `alice`.
  - Rewrite the identity file with a second fresh token; the event hub emits `token_updated` for subject `alice` within 10 s, the daemon generation is unchanged, and a normal RPC still works.
  - Write `not-a-jwt` to the file; the hub emits the typed `identity_rejected` with no error text, the connection stays alive, and a later `auth.set_token` with the last good token still succeeds (the old token stayed).
- **UI**
  - `SignIn.test.tsx`: the button calls `signIn` once, waits disabled, renders every outcome copy above, and never renders a fixture token.
  - `WorkspaceSwitch.test.tsx`: Corporate is disabled without a profile with the hint; live sessions show the refusal copy; a successful switch shows "Restarting Setu…".
  - `App.test.tsx`: no profile + Solo mode → no sign-in card; corporate + signed out → the sign-in card replaces the session area; corporate + signed in → sessions render; Settings is absent from the rail in corporate.
  - Assert `document.body.textContent` never contains the fixture token, OIDC token or refresh token.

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

All three CI jobs (`gates-linux`, `gates-windows`, `e2e-linux`) must be green on the PR head.

Don't use any of these: `#[allow(...)]`, `unwrap()` outside tests, `eslint-disable`, `@ts-ignore` / `@ts-expect-error`, `any`, non-null `!`, inline styles, `Debug` on token-bearing types.

**Manual check** (name the OS):

1. Build the SDK v1.1.0 binaries into one directory: `go build -o <dir> ./cmd/setu ./cmd/setu-daemon ./cmd/genadb-testidp` from `setu-sdk/core`.
2. Start the test-only `fake-idp` fixture with that directory and a `genadb-testidp init --grant alice:dev-A` policy; write a profile pointing at it (`http` loopback endpoints are allowed) and run the app with `SETU_CORP_PROFILE=<profile>`.
3. Screenshot: a fresh run with no profile opens Solo and shows no sign-in; switching to Corporate opens the browser and lands on "Signed in as alice"; a `genadb-testidp` token rewritten into the identity file updates the signed-in line without a restart; restarting the app with an expired token (`--ttl -1`) in the identity file shows "Your corporate session expired. Sign in via SSO to resume."; searching the DOM for the fixture token finds nothing.
4. If no corporate device is available, say so; the live-session half of P12 is covered by `corporate_commands.rs`.

Remove the temporary profile, state dir and fixture output; never commit them.

## 6. Karpathy pillars (enforced at review)

1. **Think before coding.** The PR opens with `## Assumptions & Trade-offs`: the profile schema, the restart-based switch, memory-only refresh tokens, the fake IdP fixture, and that the app reads the ID-token `sub` for the different-subject copy but leaves signature/issuer verification to the token service (it never verifies OIDC tokens itself).
2. **Simplicity first.** One profile, one corporate workspace, one sign-in entry, no managed settings UI, no directory.
3. **Surgical changes.** Touch only §2. Branch from latest `main` as `feature/DT-14-corporate-sign-in`, with atomic commits:
   - `test(desktop): …` red (unit, integration, UI, fixture)
   - `feat(desktop): …` green
4. **Goal-driven TDD.** Commit the failing tests first. Paste the red excerpt, green gate output, CI links and manual screenshots into the PR.

## 7. PR and hard stop

Open one PR against `main` titled `feat(desktop): DT-14 corporate sign-in and token rotation`, with this body:

```
Ticket: DT-14 (docs/TDD_TICKETS.md §5) · JOURNEYS P01, P11, P12 · SCREENS D01, D06

## Assumptions & Trade-offs
- …

## What changed
- one line per file

## Test evidence
- red, green, CI links, counts, manual check (OS, screenshots), no-token grep

## Out of scope (left for later tickets)
- DT-15 corporate directory/presence, DT-16 recovery/end states/P22, managed Settings (D10)
- The org token service (backend), hardware-backed keys, persisted refresh tokens
```

Then stop. Don't start another ticket, don't merge, and don't edit `docs/`.
