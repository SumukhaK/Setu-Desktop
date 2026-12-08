# Builder prompt · DT-14 · Corporate sign-in and token rotation

You are the builder for one ticket in `SumukhaK/Setu-Desktop`. Do this ticket only, open one PR, then stop.

## 0. Read first (in this order, nothing else)

1. `docs/CODEBASE_MEMORY.md` (AD-1 to AD-15, especially AD-1, AD-5, AD-7, AD-9 and AD-11).
2. `docs/TDD_TICKETS.md` §5 "DT-14", §3 P01/P11/P12, §7 "Org token service" and the SDK v1.1.1 asks.
3. `docs/JOURNEYS.md` "Corporate desktop", the J4 denials table (the P12 row), and P01/P11/P12.
4. `docs/SCREENS.md` D01, D06, D10 and "Prototype RPC boundary".
5. Setu-SDK v1.1.0 `API_SPEC.md` §1.1 (`SetToken`, `WatchIdentityFile`), §1.5 (`token_updated`, `error`), §2 startup flags, §2.1 (`auth.set_token`, `identity.public_key`), §2.3 (`-32015`/`-32016`): https://github.com/SumukhaK/Setu/blob/v1.1.0/API_SPEC.md
6. The v1.1.0 source the facts below came from: `core/internal/daemon/{daemon.go,cmd.go}`, `core/pkg/genadb/{client.go,token.go,events.go}`, `core/internal/engine/corporate.go`, and `core/cmd/genadb-testidp/main.go`.
7. The prototype (visual reference only): the `workspace-picker` button, `workspace-options`, `corporateSignIn()`, `ssoDialog()`, `corporateIssue()` and `chooseMode()` in `prototype.js`; the corresponding rules in `styles.css`.
8. The code you'll use or change: `src-tauri/src/{app,commands,daemon,events,store,rpc,lib.rs}`, `src-tauri/tests/{e2e_real_daemon.rs,support}`, `src/{App.tsx,main.tsx,app,features,state,platform,styles}`, `.github/workflows/ci.yml`, `src-tauri/Cargo.toml`.

**Facts this ticket relies on (verified on `main` and against SDK v1.1.0 by the architect):**

- There is exactly **one active supervisor** (`AppState.supervisor`), started for `Workspace::Solo` today. `Workspace::Corporate { org_slug }` and its `state_dir()` already exist; `DaemonConfig` already has `CorporateFlags { identity_file, policy_file }`; `commands/settings.rs::build_config` hardcodes `corporate: None` and must not be used for corporate.
- `Supervisor::stop()` kills and waits for a daemon **this app spawned**. For an **attached** daemon (`DaemonState::Ready { attached: true }`) it only drops the client; the daemon keeps running. v1.1.0 has no shutdown RPC. Never kill a pid from the attach record; that is SDK ask §7 item 5. This applies to a workspace switch too.
- A corporate daemon starts only if `--identity-file` **exists**; an empty file is accepted (the token is empty until a valid one arrives). A missing file exits the daemon. `identity.public_key` works before any identity token, but it still needs the daemon IPC `auth` and a writable state dir; it creates `<state>/identity.key`.
- `auth.set_token {token}` returns `{subject, token_id?, expires_at}`. It verifies locally, and on failure the old token stays and no `token_updated` is emitted. Expired (more than 30 s past `exp`) → `-32016`; malformed/wrong signature/wrong `aud`/`iss`/`typ`/`cnf.key`/missing subject → `-32015`; unreadable policy or unwritable state → `-32603` internal; `-32010` denied is unreachable in a corporate daemon. A different subject with live sessions is also `-32015` with **no distinct code or kind**; it can only be recognised from the app's own cached subject.
- The first accepted token after startup can be a different subject: the daemon's previous-subject cache is empty when the identity file starts empty.
- `token_updated` is emitted with `subject`, `token_id` and `expires_at`; `session` is omitted. `token_id` is always present in the event map (an empty string when the claim is absent); only the `auth.set_token` result omits it. The identity-file rejection `error` event has `source:"identity_file"`, `path` and `error`, with no `session`. The daemon watches the file every 2 s; empty content is skipped and rewriting the same content emits nothing.
- `FakeDaemon` accepts **one** connection. A test that needs the event hub (its own connection) plus a control client must use two fakes, as `tests/event_hub.rs` already does.
- `.github/workflows/ci.yml` builds only `setu` and `setu-daemon` for `e2e-linux`; `genadb-testidp` must be added there in the same PR or the new test self-skips.
- Rust has **no live-session cache**. `workspace_switch` and the different-subject check must call `session.list` (as `end_all_sessions` does).
- No date/time crate is a direct dependency. Add one (see §2); do not hand-roll RFC3339.
- `genadb-testidp issue` needs `--dir` (it reads `policy.json`/`idp.key` there). `--key` is the verbatim `identity.public_key` string (base64url, 43 chars). `--ttl -1` is **accepted for ~29 s** because the verifier allows 30 s skew; use `--ttl -60` for an expired token. It mints offline; no relay or device is needed.
- The prototype is visual only. Do **not** port `sso-return` (it calls `auth.set_token` from the page), `confirm-mode`/“Disconnect and switch”, or `chooseMode`'s in-place state clear. DT-14 refuses a switch with live sessions, persists and restarts.
- AD-11 currently says `token_updated` is secret-bearing and `token_id` never crosses. The approved change is to allow a **typed `token_updated` with only `subject` and `expires_at`**; `token_id` must be dropped at the bridge. `identity_rejected` is field-free.

## 1. Goal

Give Setu-Desktop a real corporate workspace: a provisioned profile, app-level SSO (Authorization Code + PKCE in the system browser), a Setu JWT bound to `identity.public_key`, and live token rotation through the daemon's identity file without restarting it or dropping sessions. A fresh install still opens Solo; corporate appears only when a valid profile exists.

`P01` is the fresh-install test: **Solo opens and no sign-in exists**. The TDD phrase “P01 corporate entry” is stale (corrected in the same docs PR as this prompt); corporate entry is D01/J1, and the tests below cover both.

Out of scope:

- Corporate directory/presence (DT-15); corporate recovery panel, other corporate codes and P22 (DT-16).
- Corporate sign-out and token revocation. Switching workspaces is **not** sign-out and must not claim to clear the token.
- Managed Settings (D10), `--relay-ca`, proxy credentials.
- The org token service itself (backend ticket, but required before DT-14 can be called production-ready).
- Hardware-backed keys, persisted refresh tokens.

## 2. Files (change only these)

```
src-tauri/src/identity/mod.rs              new module; public surface
src-tauri/src/identity/profile.rs          profile load + validation
src-tauri/src/identity/oidc.rs             PKCE, authorize URL, loopback callback, code exchange
src-tauri/src/identity/issuer_client.rs    org token-service client
src-tauri/src/identity/token_file.rs       atomic 0600 write
src-tauri/src/identity/rotation.rs         refresh deadline + one refresh attempt
src-tauri/src/commands/corporate.rs        pure corporate_status / sign_in / workspace_switch
src-tauri/src/commands/mod.rs              re-export corporate
src-tauri/src/commands/session.rs          PendingConnect::is_pending (read-only)
src-tauri/src/commands/settings.rs         import the moved validators; mode guard in apply
src-tauri/src/daemon/config.rs             move valid_port/valid_host_port/validate_relay/validate_pin here
src-tauri/src/store/workspace.rs           persisted Solo|Corporate choice
src-tauri/src/store/mod.rs                 re-export workspace
src-tauri/src/events/model.rs              token_updated + identity_rejected allowlist
src-tauri/src/app/mod.rs                   commands, startup mode, corporate supervisor, restart, gating
src-tauri/src/lib.rs                       pub mod identity;
src-tauri/Cargo.toml                       reqwest/opener/sha2/getrandom/base64/time; fake-idp bin
src/features/corporate/corporatePort.ts    type-only port
src/features/corporate/SignIn.tsx          sign-in card and states
src/features/corporate/WorkspaceSwitch.tsx rail picker dialog
src/features/corporate/*.test.ts(x)        UI tests
src/app/Shell.tsx                          picker button + chevron/mode props
src/app/Shell.test.tsx                     picker tests
src/app/WorkspacePage.tsx                  corporate gate, status line, mode subtitle
src/app/Icon.tsx                           add shield and down glyphs
src/App.tsx                                active mode, gate, switch, Settings/Devices hidden
src/App.test.tsx                           gate, bootstrap error, no-token DOM
src/main.tsx                               await the initial corporate status
src/state/sessionStore.ts                  add token_updated / identity_rejected (ignored by the reducer)
src/platform/tauri.ts                      tauriCorporatePort; unwrap HubMessage for token_updated
src/styles/app.css                         port the prototype picker/identity styles
src-tauri/tests/corporate_commands.rs      two FakeDaemons + fake OIDC/issuer
src-tauri/tests/settings_commands.rs       the corporate managed-settings guard
src-tauri/tests/e2e_real_daemon.rs         corporate rotation/rejection e2e
src-tauri/tests/support/fake_idp.rs        test-only fixture bin for the manual check
.github/workflows/ci.yml                   build genadb-testidp for e2e-linux
```

The TDD file list is a seed, not exhaustive; the extra files above are required for D01, the switch and the tests. Don't touch anything else: no `docs/`, no other features, no Tauri capabilities, no `tauri.conf.json`, no npm package. Say in the PR if any other file is unavoidable.

## 3. Decisions (fixed by the architect; do not reinterpret)

### 3.1 Workspace choice, profile and switch

- Persist the choice in `<app-data>/setu/desktop-workspace.json`: `{version:1, mode:"solo"|"corporate"}`. Missing or corrupt reads as Solo. Write it atomically, like `store/settings.rs`.
- Read the profile from `<app-data>/setu/corporate-profile.json`, or `SETU_CORP_PROFILE` (absolute) when set. The app never writes this file. Schema:

```json
{
  "version": 1,
  "org": "Northstar QA",
  "org_slug": "northstar-qa",
  "relay": "wss://relay.northstar.example:7000",
  "relay_pin": "<64 hex, optional colons>",
  "policy_file": "C:\\ProgramData\\Setu\\policy.json",
  "oidc": {
    "authorization_endpoint": "https://idp.example.com/authorize",
    "token_endpoint": "https://idp.example.com/token",
    "client_id": "setu-desktop",
    "scopes": ["openid", "profile", "email", "offline_access"],
    "redirect_port": 45871
  },
  "token_service_url": "https://setu.example.com/v1/identity"
}
```

- Corporate requires a pin, and a pin requires `wss://`; validate that pair explicitly. Move `valid_port`, `valid_host_port`, `validate_relay` and `validate_pin` from `commands/settings.rs` into `daemon/config.rs` as `pub(crate)` and reuse them. **Do not call `validate()`**: it also validates the Solo label/proxy and would reject a partial profile with the wrong error. Validate: `version == 1`; `org` 1..=80 chars; `org_slug` through `Workspace::corporate`; relay per `validate_relay` and, with the mandatory pin, `wss://`; pin per `validate_pin`; `policy_file` absolute, existing and readable; both endpoints and the token-service URL absolute `https`, except `http` on `127.0.0.1`/`localhost` for the fixture; `client_id` non-empty; `scopes` non-empty, each without whitespace, `openid` present (`offline_access` is strongly recommended and is in the example); `redirect_port` 1024..=65535. Unknown fields are allowed. The profile struct never derives `Debug`.
- Missing/invalid profile: stay Solo. The Corporate card says **"Ask your IT administrator for a corporate profile."** If the persisted mode was corporate, the Workspace page also shows **"Corporate configuration is missing or invalid. Ask your IT administrator."** Never start a corporate daemon from a partial profile.
- Startup: corporate only when the persisted mode is `corporate` **and** the profile validates. Otherwise Solo. Create the corporate state dir and an empty `<state_dir>/identity.jwt` (0600 on Unix) before starting; the SDK exits on a missing file.
- Switch (`workspace_switch`): call `session.list` for the live count and `PendingConnect::is_pending()` for a pending connect. Refuse with `live_sessions { count }` or `pending_connect`; if `session.list` fails, return `unavailable` and do not switch. Otherwise persist, stop the supervisor, return `restarting { attached }`, and let the `app/mod.rs` wrapper restart the app after 500 ms. `attached` is true only when the current state is `Ready { attached: true }`. The pure command must not import Tauri; the wrapper owns `app.restart()`. If that API is unavailable in this Tauri version, persist and return a copy telling the user to quit and reopen, and say which path you used in the PR.
- **Attached-daemon caveat:** `Supervisor::stop()` leaves an attached daemon running. Do not kill it by pid; do not spawn a second writer for the same state dir. State this in the PR trade-offs and cover it with an attached FakeDaemon test. A switch is not a sign-out and does not clear the corporate identity file.
- Corporate UI: hide **Settings**, **Devices** and **Pair new device** (DT-15 owns the directory; no pairing code exists in corporate). In the `settings_apply` wrapper, return `Err("Settings are managed by your organization.")` in corporate and never touch the corporate daemon. Leave `settings_get`, `devices_*` and `session_connect_code` registered for now; the hidden page/button is a UX boundary and the daemon grants enforce access. `session_connect_device` stays usable for a granted device id.
- `--label` uses the same `computer_name()` + saved Solo label as today. P22 and D10 (managed Settings) stay deferred.

### 3.2 Corporate daemon

- State dir: `Workspace::Corporate { org_slug }.state_dir(&app_data)`. `create_dir_all` it.
- Identity file `<state_dir>/identity.jwt`, created empty (0600 on Unix) when missing.
- Start the corporate supervisor with `DaemonConfig { relay, relay_pin, label, adb_path, proxy: None, corporate: Some(CorporateFlags { identity_file, policy_file }) }`. The profile relay is authoritative; `SETU_RELAY_URL` never applies. Do not use `build_config`.
- Start the event hub against the corporate state dir. Nicknames use the active workspace's state dir (`NicknameStore::new(&state_dir)`); Settings remains Solo-only.
- On every `Ready` generation: if the identity file is non-empty, call `auth.set_token` once to validate it. Success → record `{subject, expires_at}` (keep `token_id` native if you use it; it never crosses). `-32016` → `expired`; `-32015` → `invalid_token`; `-32603` → `daemon_error`; empty file → signed out. Cache the result per generation. Leave the file alone on failure. The initial `corporate_status` returns immediately with `starting:true`; the validation runs on `Ready` and emits `corporate-status` when it finishes, so the window never waits for the daemon.
- Call the RPCs with `client.call("identity.public_key", None)` and `client.call("auth.set_token", Some(json!({"token": token})))`; parse the shapes in `commands/corporate.rs`. Don't confuse `RpcClient::auth` (the daemon IPC handshake) with `auth.set_token` (the corporate credential).

### 3.3 SSO flow

`corporate_sign_in` is single-flight (a second call returns `in_progress`):

1. Not corporate / invalid profile → `not_corporate`.
2. Wait for the corporate daemon `Ready` (10 s) → `daemon_unavailable`.
3. Call `identity.public_key` → `{public_key}` (native only). A missing/empty key → `daemon_error`.
4. PKCE: 32 random bytes as the verifier (43-char base64url, no padding), `S256`; 32 random bytes as `state`; a fresh `nonce`.
5. Bind `127.0.0.1:<redirect_port>` before opening the browser; failure → `port_unavailable` (no random fallback: the redirect URI must match the registration).
6. Open the authorization URL with `opener`; failure → `browser_unavailable`. Put the open behind a trait/closure seam: tests replace it with an HTTP client that requests the authorize URL and follows the 302 to the loopback callback, so CI never opens a browser. Params: `response_type=code`, `client_id`, `redirect_uri=http://127.0.0.1:<port>/callback`, `scope` (space-joined), `state`, `nonce`, `code_challenge`, `code_challenge_method=S256`.
7. Accept one `GET /callback` for 5 minutes. Other paths get 404 and the listener keeps waiting. A wrong/missing `state` gets 400 and is ignored. Correct state + `error=access_denied` → `cancelled`; correct state + `code` ends the listener. Reply with a tiny HTML page ("Sign-in received. You can close this tab and return to Setu."), `text/html; charset=utf-8`, `Cache-Control: no-store`, no scripts, no code/state in the body.
8. Exchange the code at `token_endpoint`: form-encoded, `grant_type=authorization_code`, `code`, `redirect_uri`, `client_id`, `code_verifier`, no client secret. Require `id_token`; keep `access_token`/`refresh_token` when present. Non-2xx, malformed body or missing `id_token` → `issuer_rejected`; never show or log the body.
9. Call `token_service_url`: `POST` JSON `{"oidc_id_token","oidc_access_token","public_key"}` → `200 {"token":"<Setu JWT>"}`. Any other status or a missing token → `issuer_rejected`. The org token service is a backend dependency; the fake fixture stands in for tests.
10. Call `auth.set_token`. `-32016` → `expired`; `-32015` → `different_subject` only when the cached subject is non-empty, differs from the OIDC ID-token `sub`, and `session.list` shows a live session; otherwise `invalid_token`. `-32603` → `daemon_error`; `-32010` → `credential_rejected` (unreachable in corporate). If `session.list` fails, return `daemon_unavailable` rather than guessing.
11. On success, create the state dir if needed and atomically write the token to the identity file (temp + rename; 0600 on Unix; a Windows note is fine). A write failure → `save_failed`, with the signed-in identity still reported (the daemon accepted it).
12. Keep the OIDC refresh token in memory only; replace the previous one. Return `{outcome:"signed_in", subject, expires_at}`.

HTTP timeouts 15 s; response bodies capped at 64 KiB; redirects disabled for both POSTs. Use `rustls` (no OpenSSL). Never log request/response bodies, authorization URLs, codes or tokens.

### 3.4 Rotation

- After sign-in, if the OIDC response has a refresh token, start one background task for the corporate workspace. `offline_access` in the profile is recommended; if the provider returns no refresh token, rotation is best-effort and the expiry copy applies.
- Add a direct date/time crate (`time = { version = "0.3", features = ["parsing","formatting"] }` is enough) and parse `expires_at` as RFC3339. `next_refresh_at` is 5 minutes before expiry, clamped to now; unparseable → `None` (no schedule).
- On tick: OIDC `grant_type=refresh_token` → token service → `auth.set_token` → write the file. Replace a rotated refresh token in memory. On failure retry once after 60 s, then set `needs_sign_in`, emit `corporate-status`, and stop.
- Cancel the task on sign-in again, workspace switch, or quit. Add a cancel handle to `AppState`.
- Refresh tokens never persist, never cross the bridge, and never derive `Debug`. After a restart there is no refresh until the user signs in again; the identity file is still validated at startup. Say this in the PR trade-offs.

### 3.5 UI

- Rail picker (`Shell.tsx`): the static `.workspace-picker` `div` becomes a `<button type="button" aria-label="Switch workspace">` with the laptop/shield glyph, `<org>`/`Solo` strong text, `Corporate mode`/`Solo mode` small text, and a chevron (`down`). Port `.workspace-picker` border/background/hover/focus from the prototype. `Shell` takes `mode`, `org` and `onOpenSwitch`.
- `WorkspaceSwitch`: Solo and Corporate cards using `.workspace-options`/`.scenario-option` (prototype copy). Corporate is disabled without a valid profile with **"Ask your IT administrator for a corporate profile."** Refusals: **"End your live sessions before switching workspaces."** and **"Cancel the pending request before switching workspaces."** On success, **"Restarting Setu…"**.
- `SignIn` card when corporate and not signed in: `.identity-card` with the shield glyph, **"Sign in with your organization"**, a short explanation that the browser binds the token to this computer's Setu key and the page never handles it, and **Sign in via SSO**. Do not copy the prototype's "app integration work" claim. Also show the D01 configuration status: `<org>`, the relay host, and **"Policy configured · Managed by your organization."**
- States: starting ("Starting the Setu service…", button disabled), waiting for the browser (button disabled, "Waiting for your browser…"), signed in, cancelled ("Sign-in was cancelled."), invalid token ("Your corporate token is invalid. Sign in via SSO to recover."), expired ("Your corporate session expired. Sign in via SSO to resume."), `different_subject` ("Signed in as a different user. End current sessions to switch."), `daemon_error` ("Setu couldn't validate the token. Try again or contact your administrator."), `save_failed` (signed-in identity plus "Signed in, but the token could not be saved; you may need to sign in again after restart."), and every other outcome ("Couldn't sign in. Try again.").
- Signed in: keep the normal Workspace page; show **"Signed in as `<subject>`"** and the expiry in local time under the heading. A `token_updated` updates it in place, without a reload. `needs_sign_in` replaces it with the expiry copy and the SSO button; `identity_rejected` shows "The new token was rejected. Sign in again."
- In corporate: hide **Pair new device**, hide **Devices** and **Settings** from the rail, and show "Device access is managed by your organization. The directory arrives in DT-15." Keep Audit and Diagnostics.
- The Workspace heading keeps `This computer · Solo · Local-first` in Solo and uses `This computer · <org> · Corporate policy` in corporate.
- Bootstrap the initial `corporate_status` once in `main.tsx` before the first render. On a failed invoke, render a blocking alert ("Couldn't load the workspace. Restart Setu.") through `App`, **not** a silent Solo fallback; the Rust startup is authoritative.
- No token, OIDC token, refresh token, auth code or authorization URL in props, state, DOM, logs or test snapshots.
- `CorporatePort`: `status()`, `signIn()`, `switchWorkspace(mode)`, `subscribeStatus()` (the approved `corporate-status` bridge event; the ritual records it), `subscribeToken()` (filters `session-hub` for `kind:"event"` + `event.type:"token_updated"`). Implement `listen`/`invoke` only in `platform/tauri.ts`; the port file is type-only. The initial status is `{configured, mode, org, relay, starting, signedIn:{subject,expiresAt}|null, needsSignIn, problem}` — no token and no `token_id`.
- `sessionStore.reduceEvent` returns early for `token_updated` and `identity_rejected` (before the path-event block).
- Port the prototype CSS needed by this markup: `.workspace-picker` border/background/hover/focus, `.workspace-options`, `.scenario-option`, `.identity-card`, `.identity-card .status`, `.feature-icon`. Reuse `.standard-card` where it fits. No inline styles; the production CSP test must stay green.

### 3.6 Events

- Add `HubEvent::TokenUpdated { subject, expires_at }` (no `token_id`; AD-11). Parse it before the branch that requires a non-empty `session` (the daemon omits `session`). Require non-empty `subject` and `expires_at`; ignore malformed.
- Add `HubEvent::IdentityRejected` from a daemon `error` event only when `fields.source == "identity_file"`; it also has no `session`. Forward no `path` and no error text.
- Update the `events/model.rs` doc comment (not docs/; AD-11 itself is updated by the post-merge ritual). The existing test that asserts `token_updated` is ignored is the only existing assertion you may flip; add positive/negative tests for both events.
- TS: add both to the `HubEvent` union; `sessionStore` ignores them; the corporate hook consumes `token_updated` from `session-hub`. Native `corporate-status` events cover `needs_sign_in` and background failures.
- The event shapes above are SDK v1.1.0 facts; verify them in the real-daemon e2e. If the daemon behaves differently, follow the daemon, report it in the PR, and keep the parser secret-free.

### 3.7 Boundaries

- AD-1: `identity/` and `commands/` never import `tauri`; the `#[tauri::command]` wrappers and `app.restart()` live in `app/mod.rs`. The pure `workspace_switch` returns the outcome; the wrapper restarts.
- AD-5: no `Debug` on anything holding a JWT, OIDC token, refresh token, code or verifier, and on the profile (it holds the pin). Every error string that reaches a log or the UI goes through `log::redact`. Never log HTTP bodies.
- AD-9: only `platform/tauri.ts` imports `@tauri-apps/api`; features take the typed port.
- AD-11: the page allowlist still excludes `auth.set_token` and `identity.public_key`; only Rust calls them. `token_updated` carries no `token_id`, `identity_rejected` carries no fields.

## 4. TDD: write these tests first, see them fail, then implement

- **`identity/oidc.rs`**: PKCE matches RFC 7636 Appendix B; the authorize URL has exactly the eight params; callback correct state + code ends the listener, wrong state is ignored, `access_denied` → cancelled, timeout → timed out, other paths 404; code exchange posts the six form fields and no secret; non-2xx/malformed/missing `id_token` → `issuer_rejected`.
- **`identity/issuer_client.rs`**: posts exactly `{oidc_id_token, oidc_access_token, public_key}`; returns `token`; 400/500/malformed/missing token → `issuer_rejected`; no redirect.
- **`identity/token_file.rs`**: replaces an existing token, leaves no temp file; `0600` on Unix.
- **`identity/profile.rs`**: a valid `wss://` + 64-hex-pin profile parses; reject bad slug, empty/invalid pin, `wss` + missing pin, `host:port` + pin, missing policy, non-loopback `http`, bad scopes, port 80; unknown fields allowed; no `Debug`.
- **`identity/rotation.rs`**: `next_refresh_at` is expiry − 5 min, clamped to now; unparseable → `None`; one successful refresh against fakes calls `auth.set_token` and writes the file; a failure sets `needs_sign_in`.
- **`events/model.rs`**: `token_updated` parses without a `session`, keeps only `subject`/`expires_at`, drops `token_id` (assert the serialized JSON has no `token_id`); malformed missing subject/expires_at ignored; `identity_rejected` only for `source:"identity_file"` and carries no path/error; the old “ignored” assertion flips.
- **`tests/corporate_commands.rs`** (two `FakeDaemon`s where the hub and control client are both needed, plus an in-process fake OIDC/issuer on loopback and a fake browser):
  - Sign-in success: `identity.public_key` read, `auth.set_token` called once, file written, `signed_in { subject: "alice" }`, generation unchanged.
  - `-32016` → `expired`; `-32015` with a known differing subject + live session → `different_subject`; `-32015` with an empty cached subject → `invalid_token`; `-32603` → `daemon_error`; `session.list` failure during the check → `daemon_unavailable`.
  - Empty identity file → signed out; valid file → signed in; expired file → `expired`.
  - `workspace_switch`: live sessions → `live_sessions`; pending connect → `pending_connect`; `session.list` failure → `unavailable`; none → persists and returns `restarting { attached:false }`; attached FakeDaemon → `restarting { attached:true }` and the daemon is still reachable after the supervisor stops.
  - Corporate `settings_apply` returns the managed error and leaves the daemon config untouched; cover the pure guard in `tests/settings_commands.rs` (the Tauri wrapper itself is not unit-testable).
- **`tests/e2e_real_daemon.rs`** (skip unless `SETU_E2E_BIN_DIR` has `setu`, `setu-daemon`, `genadb-testidp`):
  - Missing identity file → daemon exits; create an empty file → `daemon_ready` and `identity.public_key` returns the 43-char key before any token.
  - `genadb-testidp init --dir … --relay-id … --grant alice:dev-A`; `issue --dir … --sub alice --typ user --key <pub>` → `auth.set_token` returns `subject:"alice"`, `expires_at`.
  - Rewrite the identity file with a second fresh token → `token_updated` within 10 s with `subject`/`expires_at` and **no `token_id`**, the daemon stays alive, and a normal RPC still works. Rewriting the same content emits nothing.
  - Write `not-a-jwt` → typed `identity_rejected` with no text/path; the old token is still accepted by a later `auth.set_token`.
  - An expired token (`--ttl -60`) → `-32016`.
  - Live-session rotation is covered by the FakeDaemon test; a corporate relay + `setu device --mode corporate --enroll … --policy …` is possible for a stronger test but not required.
- **UI**: `SignIn.test.tsx` covers every outcome copy and never renders a fixture token; `WorkspaceSwitch.test.tsx` covers disabled/live/pending/restarting; `App.test.tsx` covers no-profile Solo (no sign-in), corporate signed-out (sign-in card), signed-in (sessions), Settings/Devices absent in corporate, bootstrap-error alert, and `document.body.textContent` never containing the token/OIDC/refresh fixtures; `Shell.test.tsx` covers the picker button and mode text.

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

Don't use any of these: `#[allow(...)]`, `unwrap()` outside tests, `eslint-disable`, `@ts-ignore` / `@ts-expect-error`, `any`, non-null `!`, inline styles, `Debug` on token-bearing or pin-bearing types. If a gate fails for a reason you can't fix in code, stop and report the exact error.

**Manual check** (name the OS):

1. Build the SDK v1.1.0 binaries into one directory: `go build -o <dir> ./cmd/setu ./cmd/setu-daemon ./cmd/genadb-testidp` from `setu-sdk/core`.
2. Start the test-only `fake-idp` fixture with that directory and a `genadb-testidp init --grant alice:dev-A` policy; write a profile pointing at it (`http` loopback endpoints are allowed; use a `wss://127.0.0.1:7000` relay with a dummy 64-hex pin and the testidp policy) and run the app with `SETU_CORP_PROFILE=<profile>`.
3. Screenshot: a fresh run with no profile opens Solo and shows no sign-in; switching to Corporate shows the org/relay/policy status and the SSO entry; the browser sign-in lands on "Signed in as alice"; a fresh `genadb-testidp` token rewritten into the identity file updates the line without a restart; restarting with a `--ttl -60` token shows the expired copy; searching the DOM for the fixture token finds nothing.
4. If no corporate device is available, say so; the live-session half is covered by `corporate_commands.rs`. The attached-daemon switch is covered there too.
5. Remove the temporary profile, state dir and fixture output; never commit them.

## 6. Karpathy pillars (enforced at review)

1. **Think before coding.** The PR opens with `## Assumptions & Trade-offs`: the profile schema and `wss`+pin rule, the restart-based switch and the attached-daemon limit, no sign-out, memory-only refresh tokens, the fake IdP fixture, the untested org token service, and why the app does not verify OIDC ID-token signatures (it reads `sub` only).
2. **Simplicity first.** One profile, one corporate workspace, one sign-in entry, no managed settings UI, no directory, no sign-out. Keep new files under ~250 lines; don't grow `app/mod.rs` beyond the wiring.
3. **Surgical changes.** Touch only §2. Branch from latest `main` as `feature/DT-14-corporate-sign-in`, with atomic commits:
   - `test(desktop): …` red (unit, integration, UI, fixture)
   - `feat(desktop): …` green
4. **Goal-driven TDD.** Commit the failing tests first. Paste the red excerpt, green gate output, CI links and manual screenshots into the PR. List every existing test you had to change (only where the new props/union require it) and why.

## 7. PR and hard stop

Open one PR against `main` titled `feat(desktop): DT-14 corporate sign-in and token rotation`, with this body:

```
Ticket: DT-14 (docs/TDD_TICKETS.md §5) · JOURNEYS P01 (fresh install Solo), P11, P12 · SCREENS D01, D06

## Assumptions & Trade-offs
- …

## What changed
- one line per file

## Test evidence
- red, green, CI links, counts, manual check (OS, screenshots), no-token grep, changed existing tests

## Out of scope (left for later tickets)
- DT-15 corporate directory/presence, DT-16 recovery/end states/P22, managed Settings (D10)
- Corporate sign-out/revocation, the org token service (backend), hardware-backed keys, persisted refresh tokens
```

Then stop immediately. Don't start DT-15, don't edit `docs/`, and don't merge.
