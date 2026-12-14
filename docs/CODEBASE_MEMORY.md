# Setu-Desktop · codebase memory

Read this first. It replaces a repo scan. Keep it under 150 lines; update it in every post-merge ritual.

Last updated: 2026-12-14 · develop @ `3ca2edd` (BF-02 merged; UK-07 prompt issued) · SDK baseline: Setu-SDK v1.1.0 (`SumukhaK/Setu` tag `v1.1.0`, commit `921aded`)

## Pipeline

- Architect/reviewer: Claude. Builders: one ticket per PR from `docs/TDD_TICKETS.md`, branch from latest `develop` and open the PR into `develop`. `main` moves only by a release PR from `develop`; see README "Branches and merging".
- Active builder prompt: `docs/prompts/CURRENT_TASK.md`. Review fixes: `docs/REVIEW_FIX_PROMPT.md` (exists only while a PR needs changes).
- Acceptance tests: `docs/JOURNEYS.md` P01–P22 (canonical for both repos). Screens: `docs/SCREENS.md` D01–D10.
- SDK contract: https://github.com/SumukhaK/Setu/blob/v1.1.0/API_SPEC.md (§2 daemon JSON-RPC, §2.3 error table, §1.5 events). Daemon source: `core/internal/daemon/cmd.go` (flags, ready line, token file).
- CI (`.github/workflows/ci.yml`, UK-01): gates-linux, gates-windows (MSVC, LF checkout) and e2e-linux (builds `setu` + `setu-daemon` from SDK tag v1.1.0, runs `tests/e2e_real_daemon.rs` with `SETU_E2E_BIN_DIR`). All three must be green before merge; the `protect-develop` and `protect-main` rulesets enforce this.

## Stack (fixed in TDD_TICKETS.md §4)

- Tauri v2. Rust native core in `src-tauri/`; React + Vite + TypeScript (`strict: true`, no `any`) UI in `src/`.
- Rust gates: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` (run from `src-tauri/`).
- UI gates (repo root): `npm ci`, `npm run typecheck`, `lint`, `format:check`, `test` (Vitest + Testing Library, jsdom), `build`.
- UI reaches the daemon only through Tauri commands. Tokens, pairing codes and process control stay in Rust.
- Rust deps: tauri 2, tauri-plugin-single-instance 2, tokio (rt, net, io-util, sync, macros, time, process), serde, serde_json, thiserror; build: tauri-build 2, embed-resource 3 (Windows test manifest); dev: tempfile. No logging crate.
- npm: React 19 + Vite + TypeScript, @tauri-apps/api + cli, Vitest, Testing Library, ESLint flat config (typescript-eslint strictTypeChecked, react-hooks), Prettier. No UI kit, router or state library.

## Directory map

```
README.md  index.html  styles.css      prototype (fixtures, not app code)
package.json vite.config.ts tsconfig.json eslint.config.js .prettierrc.json
src/                                   React UI (Vite root; AD-9)
  index.html main.tsx App.tsx          App: page state (workspace|devices|audit|diagnostics|settings), hooks + pairing open flag stay here; main.tsx imports styles/app.css
  app/                                 Shell (chrome, rail, aria-current nav, focus h1), Icon, WorkspacePage (+ Move to tray), DevicesPage, QuitConfirm, windowLifecycle (WindowPort); styles/app.css = prototype tokens
  daemon/status.ts StatusStrip.tsx     DaemonStatus, DaemonPort, statusLabel(), useDaemonStatus(port); strip is role="status", "Checking…" until first status
  features/adb/                       adbStatus (AdbSnapshot mirror, attachmentOf exact serial, labels), useAdbStatus, SessionAdbLine (+ Connect ADB)
  features/pair/                      codeFormat.parseCodeInput, pairPort (ConnectOutcome mirror, outcomeMessage), PairDialog (draft held in App, unmount cancels a pending connect)
  features/pair-adb/                  pairAdbPort (PairAdbOutcome mirror, parseAdbPairInput, pairAdbMessage), PairAdbDialog (code local to the dialog, port hint; unmount cancels); opened from SessionCard via SessionAdbLine's Pair debugger; flag VITE_SETU_ADB_PAIR=1
  features/devices/                  devicesPort (List/Forget/Nickname outcome mirrors, messages), DeviceList (request counter), DeviceDetail (inline forget confirm, canForget), CorporateDirectory + presencePort (DT-15: Online/Offline only from a <60 s successful snapshot, else Last seen unknown)
  features/diagnostics/ settings/ audit/  DiagnosticsPage (doctor, Copy report); SettingsPage (4 fields, restart confirm, Rust verdict only); AuditPage (anchor card, Coverage detail-list, export dialog)
  features/session/                   transport (transportOf path>audit>unknown, transportLabel), StatusStrip, sessionPort (StopOutcome, stopMessage), SessionCard(clock), rejoinMachine (rejoinViewOf, nextWakeAt), RejoinBanner, EndedNotice (UK-03; DT-16 mode + corporate session-cap copy, failed Reconnect shows a RecoveryPanel)
  state/                               clock (Clock, systemClock), sessionStore (HubMessage mirrors, pure reduce(state, msg, now)), useSessions(port, clock): subscribe, then resync(); presenceStore (pure reducePresence, availabilityOf) + usePresence (mount, 30 s, focus, hub epoch bump = P21; only while the corporate Devices page is open)
  platform/tauri.ts                    tauriDaemonPort, tauriSessionHubPort, tauriSessionPort, tauriWindowPort, tauriSettingsPort, tauriDiagnosticsPort, tauriAuditPort: the only @tauri-apps/api import
src-tauri/                             lib `setu_desktop` + bin `setu-desktop` (default-run) + bin `fake-setu-daemon`
  Cargo.toml Cargo.lock build.rs       build.rs: tauri_build + Windows test manifest / WebView2Loader.dll copy (GNU)
  tauri.conf.json capabilities/ icons/ one "main" window "Setu", strict CSP (+ dev-only devCsp, UK-02), bundle inactive, no externalBin; `tauri.bundle.conf.json` overlay turns bundling + the `setu-daemon` sidecar on for `npm run bundle` only (DT-17)
  src/lib.rs                           pub mod adb; app; commands; daemon; events; identity; rpc; store;
  src/app/mod.rs tray.rs               #[cfg(not(test))] shell: single-instance, close→hide, window_hide, app_quit (QuitLatch, end sessions ≤5 s, Supervisor::stop, exit); tray Show/Quit, show_main = restore + hub.resync()
  src/app/status.rs                    AppStatus, status_of, resolve_daemon_path, resolve_relay (+ unit tests)
  src/adb/protocol.rs                  encode_request, FrameReader (4-hex framing), parse_device_list, is_loopback_serial
  src/adb/track.rs                     watcher: host:track-devices-l, AdbSnapshot Unknown|Down|Up{devices}, backoff 0.5→5 s, never starts adb
  src/adb/connect.rs                   resolve_adb_path (SETU_ADB_PATH|adb), resolve_adb_server (ANDROID_ADB_SERVER_PORT|5037), adb_connect → AdbConnectOutcome; tests: adb_track 7, adb_connect 6 (fake_adb_server, fake-adb bin)
  src/log/redact.rs                    redact(): URL userinfo, JWTs, NNNN-NNNNNN, 6-digit runs, pairing_code/token/auth_token JSON values (hand-scanned, URL/JWT first); the one native text choke point
  src/store/ mod.rs nicknames.rs settings.rs  write_json_atomic (the one temp+sync+rename JSON writer: settings, workspace, nicknames, attach record); NicknameStore (AD-14), normalize_nickname; SettingsStore (desktop-settings.json, load(fallback_relay) re-validates, bad → default)
  src/commands/settings.rs            SettingsInput/ConnectionSettings (no Debug), validate (the one validator), build_config, settings_view, apply_settings → ApplyOutcome
  src/commands/devices.rs              DeviceRow, List/Forget/NicknameOutcome, valid_device_id, list_devices, forget_device, set_nickname; diagnostics.rs: DoctorOutcome, run_doctor (30 s, all strings redacted); audit.rs: integrity_of, audit_status → AuditOutcome, export_report → ExportOutcome (AD-15, write_file removes a partial export)
  src/commands/session.rs quit.rs pair_adb.rs  PairingCode/AdbPairCode (no Debug), ConnectOutcome (DT-16: one `connect_error` mapper for both connect paths), PendingConnect slot shared by connect, connect-by-id and pair_adb, StopOutcome; quit: end_all_sessions → QuitOutcome, QuitLatch; pair_adb → PairAdbOutcome (never sends adb_path, drops output)
  tests/e2e_real_daemon.rs            real relay + phone agent + daemon; skips without SETU_E2E_BIN_DIR. Hold one adb_addr stream open across an outage: path events are per tunnel
  tests/session_commands.rs quit_commands.rs  12 + 8 tests (pairing P02/P19, stop P17, no code leak; Quit ends all, latch)
  src/events/model.rs                  SessionInfo, HubEvent (12-type allowlist incl. audit_session_start, token_updated with no token_id, identity_rejected), HubMessage, parse_notification, parse_session_list
  src/events/gate.rs                   ResyncGate: epoch, Live | Resyncing{buffer, again}
  src/events/hub.rs                    EventHub task: dedicated connection, subscribe → list → ordered forward, 1 s retry; tests/event_hub.rs: 9 (wire order, P21, P18, P17, close, auth)
  src/rpc/framing.rs client.rs         encode(), LineDecoder (1 MiB cap); RpcClient, Notification, VersionInfo
  src/rpc/errors.rs                    SetuError, from_error_object(); tests/rpc_client.rs: 13 (order, busy, notifications, disconnect, drop)
  tests/support/fake_daemon.rs fake_setu_daemon.rs  FakeDaemon (in-process JSON-RPC on 127.0.0.1:0); [[bin]] fake-setu-daemon (FAKE_DAEMON_EXIT_AFTER_MS, _NO_READY, _ARGS_FILE)
  src/daemon/workspace.rs              Workspace (Solo | Corporate{org_slug}), state_dir(), attach record r/w (AD-7)
  src/daemon/config.rs                 DaemonConfig + CorporateFlags, to_args() (no Debug: proxy creds); relay/pin validators
  src/identity/ corporate.rs workspace.rs  profile (wss+64-hex pin), OIDC PKCE/loopback, issuer client, 0600 token file, rotation; corporate_status/sign_in/switch + apply_sign_in_outcome, `corporate_config` (corporate DaemonConfig), `CorporateStatus.label`; persisted Solo|Corporate choice
  src/daemon/ready_line.rs             parse() daemon_ready: loopback listen, version >= 1.1.0
  src/daemon/supervisor.rs             Supervisor: attach-or-spawn, auth, restart backoff, Failed after 5, stop(), restart_with (DT-12)
  tests/daemon_supervisor.rs           9 supervisor tests (P18 spawn/attach/stale/crash/timeout, P17 stop/drop/runtime shutdown, non-loopback record); tests/pair_adb_commands.rs (DT-10)
docs/  JOURNEYS SCREENS TDD_TICKETS CODEBASE_MEMORY prompts/ previews/ walkthrough/
```

## Key public interfaces

- `rpc::RpcClient::connect(addr: SocketAddr) -> Result<(RpcClient, UnboundedReceiver<Notification>), SetuError>`. `RpcClient` is `Clone + Send + Sync`. Dropping the last clone closes the socket and ends the notification channel.
- `RpcClient::call(&self, method: &str, params: Option<Value>) -> Result<Value, SetuError>`: u64 ids from 1, out-of-order safe, one `-32027` retry after 100 ms.
- `RpcClient::call_cancellable(method, params, oneshot::Receiver<()>)`: on cancel sends `session.cancel {request_id: <own id>}` on the same connection and keeps awaiting the reply (→ `Cancelled`); cancel during busy back-off returns `Cancelled` without the retry (AD-12).
- `RpcClient::auth(&self, token: &str) -> Result<(), SetuError>` (expects `{ok:true}`); `RpcClient::version() -> Result<VersionInfo { version, mode, audit }, SetuError>`.
- `rpc::Notification { method: String, params: Value }` (no `Debug`, on purpose: AD-5).
- `rpc::SetuError`: `Protocol{code,message}`, `Unauthorized`, `Denied{code,kind,message}` (−32010 and every unknown code; `kind` is `""` when absent), `Unavailable`, `NotPaired`, `BadCode`, `Revoked`, `TokenInvalid`, `TokenExpired`, `NoGrant`, `Blocked`, `NoSession`, `AuditDisabled`, `Cancelled`, `AdbPairFailed`, `Unsupported`, `SessionExpired`, `PeerClosed`, `Busy`, plus client-side `FrameTooLarge`, `Disconnected`, `Io` (connect only), `UnexpectedResult`. `code() -> Option<i64>`.
- `rpc::from_error_object(&Value) -> SetuError` (missing code → `Protocol{-32603}`); `rpc::encode`, `rpc::LineDecoder::feed(&[u8]) -> Result<Vec<Vec<u8>>, SetuError>`.
- `daemon::Supervisor::start(workspace, app_data, DaemonConfig, SupervisorOptions) -> Supervisor` (Clone; returns at once). `subscribe() -> watch::Receiver<DaemonState>`; `async stop()`. `DaemonState = Starting | Ready{client: RpcClient, generation (from 1), pid, attached} | Restarting{attempt, retry_in} | Failed{reason} | Stopped` (no Debug). Dropping a Supervisor or its runtime never kills the daemon (P17). The child is a `std::process::Child`; stdout is drained on a dedicated OS thread.
- `daemon::Workspace::corporate(slug)` validates `[a-z0-9-]{1,63}`, no leading `-`. `read_attach_record` / `write_attach_record` (atomic) / `remove_attach_record`. Attach only to loopback records.
- `app::status::AppStatus` (serde tag `state`, snake_case): `NotConfigured | Starting | Ready{version: Option<String>, attached, generation} | Restarting{attempt, retry_in_ms} | Failed{reason} | Stopped`. Native → UI: `invoke("daemon_status")` + event `"daemon-status"`.
- `app::run()` (not in unit-test builds): loads `SettingsStore`, then `build_config(daemon_path, resolve_relay(env, compile-time), &settings, computer_name())`; `None` → NotConfigured, no supervisor. Never stops the daemon on close. Commands `settings_get`, `settings_apply`.
- `Supervisor::restart_with(config) -> RestartOutcome {Restarting, NotOwned}`: attached Ready → NotOwned; live task gets `Control::Restart` (kill + reap owned child, Starting, failures reset; applies during backoff); an ended task is replaced on the same watch sender. `generation` is a shared atomic, bumped only on Ready.
- `daemon::connect_authenticated(listen, &state_dir) -> Result<(RpcClient, Receiver<Notification>), SetuError>`: loopback only, token from `<state>/daemon.token`; else `Unauthorized`. `DaemonState::Ready` now has `listen: SocketAddr`.
- `events::start(watch::Receiver<DaemonState>, state_dir) -> (EventHub, UnboundedReceiver<HubMessage>)`; `EventHub::resync()`. `HubMessage` (tag `kind`): `Snapshot{epoch, generation, sessions}` | `Event{epoch, generation, event}` | `Unavailable{generation}`. `HubEvent` (tag `type`): listening, session_up, retrying, session_down{abnormal}, path_down/up/lost{tunnel_id}, session_expired, peer_closed, audit_session_start{device_id, tunnel_id, transport}. Native → UI: event `"session-hub"` + command `session_resync`.
- UI store: snapshot replaces `live` (epoch must not go back); events need `synced` and the same epoch; terminal events move a live session to `ended` (max 20, first reason wins); path events for non-live sessions or `lost` tunnels are ignored; `unavailable` clears `live`. `audit_session_start` sets `auditTransport` only on exactly one live session with that device. Tunnel states: up{at} | down{since} (a repeated path_down keeps since) | lost{at}.
- Pairing: commands `session_connect_code(code) -> ConnectOutcome` (tag `outcome`: connected | malformed | not_ready | already_pending | bad_code | unavailable | cancelled | failed{code}) and `session_cancel_connect() -> bool`; client = current `Ready.client`. Rust re-validates `^\d{4}-\d{6}$`. `session_stop(session_id) -> StopOutcome` (stopped | no_session | not_ready | invalid | failed{code}); Rust validates `^s[0-9]{1,9}$`. DT-08: `session_connect_device(device_id)` (same slot; + not_paired, revoked; DT-16 + denied, token_invalid, token_expired, no_grant, blocked; `features/corporate/endStates.recoveryOf(outcome, mode)` gives one message + optional Sign in via SSO, never a retry), `devices_list`, `devices_forget`, `device_set_nickname`.
- ADB: event `"adb-status"` + commands `adb_status` / `adb_connect(adb_addr) -> AdbConnectOutcome` (connected | not_loopback | missing | timed_out | failed{detail ≤200}). The watcher runs even without a relay.
- UI: `DaemonPort { current(), subscribe(cb) → Promise<unsubscribe> }`; `useDaemonStatus` subscribes first, a pushed status beats a late `current()`.
- Test support: `FakeDaemon::start()`, `addr()`, `received()`, `wait_for_requests(n)`, `reply_with`, `reply_with_error`, delayed/reversed replies, `send_raw`, notifications, `close()`. Unscripted methods get `-32601`.

## Wired SDK v1.1.0 bindings

| RPC / event | Wired in | Ticket |
| --- | --- | --- |
| JSON-RPC framing, ids, concurrency, `-32027` retry | `rpc::client` | DT-01 |
| §2.3 error table (−32700..−32603, −32001, −32010..−32027) | `rpc::errors` | DT-01 |
| `auth {token}`, `version` | `RpcClient::auth`, `RpcClient::version` | DT-01 |
| `event`, `events.dropped` notifications (raw) | `Notification` channel | DT-01 |
| daemon flags §2, `daemon_ready`, `daemon.token` | `daemon::{config, ready_line, supervisor}` | DT-02 |
| `version` shown in the status strip once Ready | `app::shell` forwarder → `AppStatus::Ready.version` | DT-03a |
| ADB host `host:track-devices-l`, `adb connect <adb_addr>` | `adb::{protocol, track, connect}` → `features/adb` | DT-05 |
| `session.connect {pairing_code, timeout_ms}`, `session.cancel {request_id}` | `rpc::call_cancellable`, `commands::session`, `features/pair` | DT-04 |
| `events.subscribe`, `event`, `events.dropped`, `session.list` | `events::{hub, gate, model}` → `src/state/sessionStore.ts` | DT-03b |
| `session.stop`, audit `session_start` (transport fallback), `path_up` transport | `commands::session`, `events::model` → `features/session` | DT-06 |
| `devices.list`, `devices.forget`, `session.connect {device_id}` | `commands::devices`, `connect_with_device` → `features/devices` | DT-08 |
| `devices.presence` (no params; `transport`/`connected_at` dropped at the bridge) | `commands::devices::device_presence` (10 s) → `devices_presence` → `features/devices/CorporateDirectory` | DT-15 |
| `path_down` / `path_up` / `path_lost` banners (holding ≥ 10 s, lost only from the SDK; BF-01: a lost tunnel is superseded once local ADB turns attached after it, because a reattach opens a new tunnel with no path events) | `features/session/{rejoinMachine, RejoinBanner}` | DT-07 |

## Architecture decisions (binding on builders)

- AD-1: `src-tauri` keeps the lib target `setu_desktop`; the Tauri app binary is `setu-desktop` (DT-03a). Tauri code lives only in `app/` (the `shell` module is `#[cfg(not(test))]`, so lib unit tests stay GUI-free); `daemon/` and `rpc/` never import tauri.
- AD-2: RPC errors map by numeric `code`; `data.kind` is kept for display/logs. Unknown server codes become `SetuError::Denied`. Never guess a specific error.
- AD-3: Any framing or protocol violation (line over 1 MiB, invalid JSON, EOF, write failure) closes the connection and fails every pending call with `Disconnected`. Dropping the last `RpcClient` also closes it. The DT-02 supervisor owns reconnecting.
- AD-4: `-32027 busy` is retried once inside the client after 100 ms. A second busy is returned.
- AD-5: Never log or persist secrets (`auth.token`, `pairing_code`, JWTs, proxy credentials). Types that can hold them don't derive `Debug`, or redact it. DT-10 adds the redaction layer.
- AD-6 (DT-02): The supervisor takes the daemon executable path as input. Bundled as a Tauri sidecar since DT-17 (AD-8).
- AD-8 (DT-03a, DT-17): The app resolves the daemon at runtime: `SETU_DAEMON_PATH` if set, else `setu-daemon[.exe]` next to the app executable, where the bundled sidecar lands. `externalBin` fails any build when `binaries/setu-daemon-<triple>` is missing, so it lives only in the `tauri.bundle.conf.json` overlay. `npm run sidecar` (`scripts/sidecar/`) builds the daemon from the pinned SDK commit and refuses a commit or SHA-256 mismatch (`daemon-pin.json`, six triples incl. windows-gnu = msvc bytes). The `fake-*` test bins need the `test-support` feature (self dev-dependency), so installers never ship them. The Solo relay URL comes from `SETU_RELAY_URL` (runtime env, then compile-time `option_env!`) as the fallback; since DT-12 a saved Settings relay wins. Without either the app shows "No relay configured" and starts no supervisor.
- AD-9 (DT-03a): UI ports. React code never imports `@tauri-apps/api` outside `src/platform/tauri.ts`; features take a typed port (`DaemonPort`) so Vitest uses a fake. Native → UI state is pushed as Tauri events plus one initial `invoke` read; payloads are plain serde structs that can't hold secrets.
- AD-10 (DT-03b): The supervisor's connection is the liveness probe and never subscribes. The event hub opens its own authenticated connection (`connect_authenticated`), calls `events.subscribe` before `session.list`, and the Rust `ResyncGate` holds events until the snapshot (P21). The UI reducer's epoch/liveness checks are a second line of defence, not the ordering mechanism.
- AD-11 (DT-03b): Raw daemon events never cross the bridge. Only the typed `HubEvent` allowlist does; unknown, malformed and secret-bearing types (`audit`, `token_updated`, `pairing_code`, …) are dropped, and error strings are never forwarded. DT-06 allows one audit shape: `audit_session_start{device_id, tunnel_id, transport}` (desktop role, 16-hex tunnel, known transport); `user`/`token_id` never cross.
- AD-12 (DT-04): JSON-RPC ids never leave `rpc/`. Cancellation is a signal into `call_cancellable`, which cancels its own in-flight id on the same connection.
- AD-13 (DT-05): Local ADB is observed, never trusted from the UI. Only loopback serials cross the bridge; `adb connect` runs only in Rust for a loopback `SocketAddr`; attachment = exact serial match in state `device`.
- AD-14 (DT-08): nicknames are a desktop-only JSON file `<state_dir>/desktop-nicknames.json` (`{version:1, nicknames:{<exact id>: name}}`, atomic write, corrupt → empty), not SQLite. Ids are byte-exact and never normalised; nicknames never reach the daemon.
- AD-15 (DT-13): audit exports are written by Rust to the OS Downloads folder as `setu-audit-<unix>[-tampered].<ext>` (`create_new`, `-1`..`-9` on a clash); no file picker until a ticket adds the dialog plugin. Settings (DT-12) live in `desktop-settings.json`; the proxy and relay reject userinfo, so no credential is stored.
- AD-7 (DT-02): `setu-daemon` v1.1.0 has no single-instance guard per state dir. The app records the live daemon in `<state>/desktop-daemon.json` (`listen`, `pid`, `version`; no secrets). On start it attaches when that address authenticates with `<state>/daemon.token`, else it spawns.

## Completed tickets

| Ticket | PR | Summary |
| --- | --- | --- |
| DT-17, BF-01, BF-02 | [#68](https://github.com/SumukhaK/Setu-Desktop/pull/68) [#66](https://github.com/SumukhaK/Setu-Desktop/pull/66) [#63](https://github.com/SumukhaK/Setu-Desktop/pull/63) [#64](https://github.com/SumukhaK/Setu-Desktop/pull/64) | Packaging: pinned, checksummed daemon sidecar built from source, bundle overlay, fakes behind `test-support`, deb content check in e2e-linux, sidecar digest proven on gates-windows. Reviewer fix #64: windows-gnu host triple, failed-build temp cleanup. Manual NSIS install reached Ready on Windows. BF-01 (#66): lost banner clears on an ADB attach after the loss (#55); no review round. BF-02 (#68, #69): Windows GNU dev preflight + README Windows section (#53). |
| DT-14..DT-16 | [#50](https://github.com/SumukhaK/Setu-Desktop/pull/50) [#51](https://github.com/SumukhaK/Setu-Desktop/pull/51) [#58](https://github.com/SumukhaK/Setu-Desktop/pull/58) [#60](https://github.com/SumukhaK/Setu-Desktop/pull/60) | DT-16: corporate connect outcomes + RecoveryPanel (SSO for -32010/-32015/-32016), corporate session-cap copy, no countdown (P13), read-only "unverified" label line, real-relay recovery e2e (no_grant, unavailable, connected, admin revoke); no review round. DT-15: corporate Devices page from `devices.presence` (granted devices, nickname, connect, no forget), freshness rule in `presenceStore`, real-relay presence e2e; no review round. DT-14: Corporate workspace: validated profile (`wss` + pin), OIDC code+PKCE in the system browser, native `identity.public_key` → token service → `auth.set_token` → atomic identity file, rotation, restart-based switch, typed `token_updated` (no `token_id`) and `identity_rejected`. Review fixes #51: callback `%` panic, 64 KiB streamed cap, P12 status retention, save-failed notice. Manual browser check pending. |
| DT-01, DT-02 | [#3](https://github.com/SumukhaK/Setu-Desktop/pull/3) [#6](https://github.com/SumukhaK/Setu-Desktop/pull/6) | JSON-RPC client core, full error table, framing, busy retry, FakeDaemon (one review round: connection leak on drop). Daemon supervisor, workspaces, attach record, ready line, fake daemon bin (one review round: `kill_on_drop` broke P17; token could go to a non-loopback record). |
| UK-05, UK-06 | [#46](https://github.com/SumukhaK/Setu-Desktop/pull/46) [#56](https://github.com/SumukhaK/Setu-Desktop/pull/56) | UK-05: seven nits (redact order, pairing-port hint, Settings BOM, Coverage detail-list, export result placement, warnings keyed by index, partial export removed). UK-06 upkeep pass (no behaviour change): `store::write_json_atomic` replaces four copies, `TokenInfo.token_id` (never read) and `CorporateProfile::identity_file` removed, unused re-exports dropped, `corporate_commands.rs` redirect-port race fixed. knip + a crate-wide dead-code scan found nothing else. |
| DT-13 | [#44](https://github.com/SumukhaK/Setu-Desktop/pull/44) | Audit log: `integrity_of` in Rust (only valid + anchor verified is Verified), Coverage summary, export to Downloads (AD-15), real-daemon e2e with `--audit on`. No review round; UK-05 fixed its four nits. |
| DT-12 | [#41](https://github.com/SumukhaK/Setu-Desktop/pull/41) | Settings (name, relay, pin, proxy), Rust validator, `restart_with`, restart confirm. Reviewer fix #42: `load` dropped a pin saved for the built-in wss relay; UK-05 removed the BOM. |
| DT-10, DT-11 | [#37](https://github.com/SumukhaK/Setu-Desktop/pull/37) [#39](https://github.com/SumukhaK/Setu-Desktop/pull/39) | DT-11: Diagnostics page: `doctor` RPC with 30 s timeout, redact gains URL-userinfo and JWT rules, generic unknown checks, Run again, Copy report. No review round; UK-05 moved URL/JWT ahead of the digit rules. DT-10: Android 11+ `session.pair_adb` behind `VITE_SETU_ADB_PAIR=1`, shared pending slot, `log/redact.rs`. No review round; UK-05 added the port hint. |
| UK-03, UK-04 | [#31](https://github.com/SumukhaK/Setu-Desktop/pull/31) [#35](https://github.com/SumukhaK/Setu-Desktop/pull/35) | UK-03: Solo end-state notices (peer_closed + reason, expired, abnormal), Dismiss kept in App, manual Reconnect via `DevicesPort.connect`, notice hides once the device is live again. No review round. UK-04: Seven nits: rejected invokes caught (PairDialog, DeviceList, DeviceDetail), RejoinBanner re-arms on tick, hub `Unavailable` once per generation, build.rs finds `$PROFILE` by name, PairDialog draft lives in App and unmount cancels a pending connect, tray left click restores only, Quit retry. No review round. |
| DT-09 | [#33](https://github.com/SumukhaK/Setu-Desktop/pull/33) | Tray (Show/Quit), close hides, restore resyncs, Quit confirm in UI then `end_all_sessions` + `Supervisor::stop()`. No review round; builder caught the prompt's `-32012` error (`-32012` = NotPaired, `-32020` = NoSession). |
| UK-01, UK-02 | [#26](https://github.com/SumukhaK/Setu-Desktop/pull/26) [#29](https://github.com/SumukhaK/Setu-Desktop/pull/29) | CI on Linux + Windows MSVC and a real-daemon e2e job (reviewer fix #27 kept one ADB stream open across the outage); app shell, rail, pages, one stylesheet, dev-only CSP. |
| DT-08 | [#24](https://github.com/SumukhaK/Setu-Desktop/pull/24) | Saved devices list, nicknames (AD-14), connect by id, forget with inline confirm, SlotGuard token fix. No review round; gates re-run on Linux and a live run against daemon v1.1.0 passed. |
| DT-03a..DT-07 | [#11](https://github.com/SumukhaK/Setu-Desktop/pull/11) [#13](https://github.com/SumukhaK/Setu-Desktop/pull/13) [#15](https://github.com/SumukhaK/Setu-Desktop/pull/15) [#17](https://github.com/SumukhaK/Setu-Desktop/pull/17) [#19](https://github.com/SumukhaK/Setu-Desktop/pull/19) [#21](https://github.com/SumukhaK/Setu-Desktop/pull/21) | Tauri shell + status strip; event hub (resync gate, allowlist) + session store; pairing dialog + `call_cancellable`; ADB watcher + `adb connect`; session card + Disconnect; rejoin banners. No review rounds; gates re-run on Linux; `session.list` empty is `[]`. |

## Open items
- Active ticket: UK-07 · Flaky corporate tests and review nits (prompt issued 2026-12-14). BF-01 (#66) and BF-02 (#68, fix #69: `npm run dev:desktop` = `scripts/dev/` GNU preflight) merged; issues #55/#53 close when `develop` reaches `main` (release PR pending). Known flake UK-07: `corporate_commands.rs` (attached-switch test ~1 in 15 local runs: the attach authenticates, then the connection ends and the watch skips Ready; plus one Windows sign-in failure). DT-14 is merged (#50, review fixes #51): profile + SSO/PKCE + identity-file rotation + restart-based workspace switch; the page-visible `token_updated` carries no `token_id`; an attached daemon survives a switch (SDK ask §7 item 5), and corporate sign-out is still unowned. The manual fake-IdP/system-browser check was not run; automated coverage is green, and the org token service remains a backend dependency. 2026-12-08 cross-device pass (main @ `76c6ad9`): desktop paired with Setu mobile on a POCO F1 (Android 10, `dev-4OrH8376`) through a Solo relay on `192.168.1.5:7000`; session live and the outage lost banner appeared, but ADB attach is blocked by the phone's "Wireless debugging unreachable" warning (mobile-side gap).
- Older notes: 2026-11-22 audit (TDD_TICKETS §5a) — UK-01..UK-04 done (#26, #29, #31, #35); v1.1.0 has no shutdown RPC, so an attached daemon survives Quit with no sessions (SDK ask §7 item 5); `session.stop` emits `path_down` just before `session_down`. Design rebase (#8): the phone's session label is **Connected as (unverified)**; the T−5 warning hook has no v1.1.0 source, so native code must never feed it a credential `expires_at`; the page allowlist excludes `auth.set_token` and `identity.public_key` (native only, DT-14).
- SDK v1.1.1 asks and backend items: TDD_TICKETS.md §7. DT-10 stays behind a flag until the device-lab gate passes. v1.1.0 prints only `daemon_ready` on stdout; if a future daemon writes more, recheck the drain thread on SDK upgrades.
