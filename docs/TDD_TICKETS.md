# Setu re-review against Setu-SDK v1.1.0, with TDD tickets

Re-review date: 2026-11-19 · Reviewed: `SumukhaK/Setu-Desktop` main @ `57fd2d2`, `SumukhaK/Setu-mobile` main @ `2f26889`, `SumukhaK/Setu` tag `v1.1.0` @ `921aded` · Read-only, no repository was changed, MP4s ignored.

Companion to the first architecture and UX audit against v1.0.1.

> **Status in this repository.** The section 2 and section 3 baseline updates are applied in [Setu-Desktop `docs/JOURNEYS.md`](https://github.com/SumukhaK/Setu-Desktop/blob/main/docs/JOURNEYS.md) (canonical, including P01–P22) and in each repository's `docs/SCREENS.md`. The section 2.7 v1.1.0 fixtures are applied in both browser prototypes (2026-11-19 design rebase); the review text below is kept as written on its review date. Device-lab and native implementation gates remain. The same file lives in both Setu-Desktop and Setu-mobile.

## Ticket status (Setu-Desktop)

Updated by the post-merge ritual. Android (AT-*) status is tracked in Setu-mobile's copy of this file.

- [x] DT-01 · JSON-RPC client core · Done in [#3](https://github.com/SumukhaK/Setu-Desktop/pull/3)
- [x] DT-02 · Daemon supervisor and workspaces · Done in [#6](https://github.com/SumukhaK/Setu-Desktop/pull/6)
- [x] DT-03a · App shell and UI scaffold · Done in [#11](https://github.com/SumukhaK/Setu-Desktop/pull/11)
- [x] DT-03b · Event hub and session store · Done in [#13](https://github.com/SumukhaK/Setu-Desktop/pull/13)
- [x] DT-04 · Solo pairing form with cancel · Done in [#15](https://github.com/SumukhaK/Setu-Desktop/pull/15)
- [x] DT-05 · Local ADB adapter · Done in [#17](https://github.com/SumukhaK/Setu-Desktop/pull/17)
- [x] DT-06 · Session card and status strip · Done in [#19](https://github.com/SumukhaK/Setu-Desktop/pull/19)
- [x] DT-07 · Path and rejoin banners · Done in [#21](https://github.com/SumukhaK/Setu-Desktop/pull/21)
- [x] DT-08 · Devices list, forget and nicknames (solo) · Done in [#24](https://github.com/SumukhaK/Setu-Desktop/pull/24)
- [x] UK-01 · CI and real-daemon smoke test · Done in [#26](https://github.com/SumukhaK/Setu-Desktop/pull/26)
- [x] UK-02 · App shell: navigation rail, pages and styling · Done in [#29](https://github.com/SumukhaK/Setu-Desktop/pull/29)
- [x] UK-03 · Solo end states and Reconnect · Done in [#31](https://github.com/SumukhaK/Setu-Desktop/pull/31)
- [x] UK-04 · Robustness nits · Done in [#35](https://github.com/SumukhaK/Setu-Desktop/pull/35)
- [x] DT-09 · Tray and background · Done in [#33](https://github.com/SumukhaK/Setu-Desktop/pull/33)
- [x] DT-10 · Android 11+ debugger pairing · Done in [#37](https://github.com/SumukhaK/Setu-Desktop/pull/37) (behind `VITE_SETU_ADB_PAIR=1`)
- [x] DT-11 · Diagnostics · Done in [#39](https://github.com/SumukhaK/Setu-Desktop/pull/39)
- [x] DT-12 · Settings: relay, pin, proxy · Done in [#41](https://github.com/SumukhaK/Setu-Desktop/pull/41) (reviewer fix [#42](https://github.com/SumukhaK/Setu-Desktop/pull/42))
- [x] UK-05 · Small review nits (redact order, pairing-port hint, BOM, audit page) · Done in [#46](https://github.com/SumukhaK/Setu-Desktop/pull/46)
- [x] DT-13 · This Computer's Audit Log · Done in [#44](https://github.com/SumukhaK/Setu-Desktop/pull/44)
- [x] DT-14 · Corporate sign-in and token rotation · Done in [#50](https://github.com/SumukhaK/Setu-Desktop/pull/50) (review fixes [#51](https://github.com/SumukhaK/Setu-Desktop/pull/51))
- [x] UK-06 · Upkeep pass: dead code and duplicate writers · Done in [#56](https://github.com/SumukhaK/Setu-Desktop/pull/56)
- [x] DT-15 · Corporate device directory · Done in [#58](https://github.com/SumukhaK/Setu-Desktop/pull/58)
- [x] DT-16 · Corporate recovery and end states · Done in [#60](https://github.com/SumukhaK/Setu-Desktop/pull/60)
- [x] DT-17 · Packaging and daemon sidecar · Done in [#63](https://github.com/SumukhaK/Setu-Desktop/pull/63) (reviewer fix [#64](https://github.com/SumukhaK/Setu-Desktop/pull/64))
- [x] BF-01 · Lost banner stays after ADB reattaches ([#55](https://github.com/SumukhaK/Setu-Desktop/issues/55)) · Done in [#66](https://github.com/SumukhaK/Setu-Desktop/pull/66)
- [x] BF-02 · Windows GNU dev build setup and check ([#53](https://github.com/SumukhaK/Setu-Desktop/issues/53)) · Done in [#68](https://github.com/SumukhaK/Setu-Desktop/pull/68) (reviewer fix [#69](https://github.com/SumukhaK/Setu-Desktop/pull/69))
- [x] UK-07 · Flaky corporate tests and DT-15/DT-16 nits · Done in [#71](https://github.com/SumukhaK/Setu-Desktop/pull/71)
- [x] BF-03 · Installed Windows app opens console windows for the daemon and adb · Done in [#73](https://github.com/SumukhaK/Setu-Desktop/pull/73)
- [x] BF-04 · Connect ADB needs adb on PATH and a running ADB server · Done in [#74](https://github.com/SumukhaK/Setu-Desktop/pull/74)
- [x] BF-05 · First run without a relay is a dead end · Done in [#74](https://github.com/SumukhaK/Setu-Desktop/pull/74)
- [x] BF-06 · An old end notice returns after a later Disconnect · Done in [#75](https://github.com/SumukhaK/Setu-Desktop/pull/75)
- [x] BF-07 · Clearing the relay keeps the old one running · Done in [#76](https://github.com/SumukhaK/Setu-Desktop/pull/76)
- [x] DT-18 · Corporate sign-out, Corporate Settings and recovery messages · Done in [#78](https://github.com/SumukhaK/Setu-Desktop/pull/78)
- [x] BF-08 · Corporate can't be opened on a fresh install · Done in [#78](https://github.com/SumukhaK/Setu-Desktop/pull/78)
- [x] DT-19 · Saved devices on the Workspace page · Done in [#79](https://github.com/SumukhaK/Setu-Desktop/pull/79)
- [x] DT-20 · Relays with a private certificate authority · Done in [#79](https://github.com/SumukhaK/Setu-Desktop/pull/79)
- [x] DT-21 · Audit log: choose the folder, and audit in Solo · Done in [#79](https://github.com/SumukhaK/Setu-Desktop/pull/79)
- [x] BF-09 · A service left over from a crash can't be restarted or stopped · Done in [#79](https://github.com/SumukhaK/Setu-Desktop/pull/79)

---

## 0. Verdict

**The design-level flaws from the first audit are fixed. But the specs were aligned to v1.0.1, not v1.1.0, so they are now one SDK version behind.** Every "magic" state is gone, and `JOURNEYS.md` is honest about what was missing. The problem is that it still labels as "SDK or service gap" most of the capabilities v1.1.0 now ships. If you hand the current specs to a builder model, it will build workarounds, "Unknown" placeholders and "integration preview" banners for things the SDK now provides natively.

Before Ticket 1, do a docs-only pass. Rebase `JOURNEYS.md`, both `SCREENS.md` files and both prototypes onto v1.1.0 (section 2), and replace P05, P10, P12 and P14 as written in section 3. It's roughly a day of work and prevents a whole class of wrong code.

Four things are still open after v1.1.0. They are small, but they matter for a corporate product:

1. **The phone cannot trust the "who is connected" name, even in corporate.** `peer_label` prefers the label the desktop sends about itself over the verified corporate user (`device.go` `peerLabel`). Bob's desktop can announce itself as "alice". The SDK needs to expose the verified subject separately (proposed `peer_user`, `peer_fingerprint`). Until then the phone UI must label the text as "Computer name (unverified)".
2. **The desktop learns the transport (LAN vs relay) only after an outage.** `path_up` and `path_down` carry `transport`, but nothing reports it when the session first connects. `session_up` has none, and the audit `session_start` record exists only when audit is on. Solo shows "Path unknown" until the first drop. Proposed fix: add `transport` to `session_up` or a `stream_open` event.
3. **The session cap is now enforced, but its deadline is not exposed.** `max_session_seconds` is a hard cap (`-32025`), but `SessionInfo` has no `expires_at`, and the phone may hold a lower per-device cap. The prototype's "Corporate time limit in 5 minutes" banner is still unbacked. Keep P13 gated, and render a good end state on `-32025`.
4. **Solo pins are still permanent on the phone.** There is no trusted-desktop list or revoke. Ending a session works now (`endSession`), but the desktop can reconnect while the phone is hosting. That's acceptable for a corporate-first product (corporate uses grants and relay revocation), but say so in the solo copy.

---

## 1. First-audit fixes: status

| First-audit item | Status | Evidence |
| --- | --- | --- |
| Phone approval, "awaiting approval", opt-in "remember" | Fixed: removed | JOURNEYS J3.4, P01 |
| Pairing code timer, renew, alphanumeric format | Fixed: digits-only `NNNN-NNNNNN`, no timer | J1, P02, P03 |
| Pairing code on lock screen | Fixed in spec | J2 Android 13+ row, P06. See section 2.6 for a conflict with SDK 4.4 |
| Android 11+ vs Android 10 / cellular branch | Fixed | J2 table, A02 to A04, P04 |
| `adb pair` for Android 11+ | Spec'd as a gap; **now native in v1.1.0** | Update J2 and P05 (section 2.1) |
| OEM battery, MIUI install, notification permission | Fixed | J2, A05 |
| "ADB attached" from local adb, not the SDK | Fixed | J3.3, P09 |
| Fake RTT, region, offline badges | Fixed: removed; "Path unknown" | J3.2, D04 |
| Reconnect UX (silent, holding, lost) | Spec'd as a gap; **now native** (`path_*` events) | Update J5, P14 |
| Daemon serial dispatch, no cancel | Not addressed in spec; **now native** | New tickets DT-01, DT-04 |
| Token refresh without restart | Spec'd as a gap; **now native** (`auth.set_token`, identity-file watch) | Update J4, P12 |
| Corporate directory and presence | Spec'd as a gap; **now native** for corporate (`devices.presence`) | Update J3.1, P08 |
| Persisted revocation | **Now native** (relay `revocations.json`) | J4 note on revocation |
| Session cap | **Now a hard cap** (`-32025`); deadline still not exposed | J4 row, P13 |
| Grant map leaked to phones | **Now native** (`scopePolicyJson`, `/v1/policy?device=`) | J1 EMM note |
| Email OTP accounts | Fixed: solo has no account; corporate uses OIDC with PKCE | J1, D01 |
| Desktop "Solo locked" theatre | Fixed: marked informational | J1 |
| Audit page integrity-first, SDK export | Fixed | J6, D08, P15 |
| `doctor` diagnostics, relay, pin and proxy settings | Fixed | J6, D09, D10, P16 |
| Duplicate journey docs | Fixed: Android links to the desktop's canonical `JOURNEYS.md` | `Setu-mobile/docs/SCREENS.md` |

---

## 2. What to change in JOURNEYS.md, SCREENS.md and the prototypes for v1.1.0

### 2.1 Global

- Change the baseline line to: Setu SDK **v1.1.0** at `921aded`. Re-point every `d6335c6` source link to the v1.1.0 tag. Update the desktop footer "Setu SDK v1.0.1" and the Android host text "Setu SDK v1.0.1 reports host status…".
- Turn each "SDK or service gap" paragraph into an "SDK binding" paragraph naming the method or event below. Keep "SDK or service gap" only for the four open items in section 0.
- Add a version-skew rule. A v1.1 desktop talking to a v1.0 phone agent gets `-32024 unsupported` for `pair_adb`, and receives no `peer_closed` or session events from that phone. Show "Update Setu on the phone to use this", and never a generic error.

### 2.2 J2 · Android 11+ pairing

Replace the whole "SDK or service gap" paragraph with:

> Desktop calls `session.pair_adb {device_id, pairing_code, pairing_port?, timeout_ms?}`. `pairing_port` 0 or absent asks the phone to discover `_adb-tls-pairing._tcp` itself, so the form can make the port optional. The six-digit code goes only to the local `adb pair`, and travels inside adb's SPAKE2 exchange, which the tunnel also encrypts. Result: `{device_id, paired, transport, output?}`. Errors: `-32023 adb_pair_failed` (wrong code, dialog closed, wrong port) and `-32024 unsupported` (phone runs a 1.0 agent). An `adb_pair` event reports the outcome. The daemon flag `--adb PATH` selects adb.

D05 drops "requires an adapter and hardware validation". It stays behind a feature flag only until the device-lab run passes. Remove the desktop prototype's `wirelessDialog` notice "SDK v1.0.1 has no dedicated pairing RPC", and make the port field optional with the hint "Leave empty to let the phone find it".

### 2.3 J3 · Device selection, transport and peers

- **J3.1, corporate:** list devices from `devices.presence` → `{device_id, online, connected_at?, transport?, sessions}`. It contains only the user's granted devices, and revoked devices show as offline. Poll every 30 s, and also on `events.dropped` and on window focus. Fresh means the last successful poll was under 60 s ago; anything older shows "Last seen unknown". Solo keeps `devices.list` with presence unknown. Note that `transport` here is how the phone reaches the relay, not the session path, so don't show it as the session's path.
- **J3.2, transport strip:** show the path from the latest `path_up` / `path_down` `transport` for that session's tunnel. Before any path event, use the audit `session_start.transport` when audit is on (corporate always). Otherwise show "Path unknown". This is open item 2.
- **J3.4, Android peers:** bind `SetuManager.sessions: StateFlow<List<DeviceSession>>` with `id`, `peerLabel`, `transport`, `kind` (`adb` or `adb-pair`), `openedAtMs` and `path`. Each row gets an **End** button → `endSession(id)`. The desktop then receives `-32026 peer_closed` and does not retry. Show the label as "Computer name (unverified)" plus `transport` (open item 1). In A08, remove "Current peer Unknown / Peer transport Unknown / future SDK event".
- **Desktop label:** the desktop starts the daemon with `--label "<user-chosen computer name, default hostname>"`. Otherwise the phone shows `desktop-<8 hex>`.

### 2.4 J4 · Corporate denials

Add rows:

| Signal | Screen and recovery |
| --- | --- |
| `-32025` session_expired / `session_expired` event | **Your organization's session time limit was reached.** One-click **Reconnect** runs a fresh `session.connect` (re-authenticates). No retry loop. |
| `-32026` peer_closed / `peer_closed` event | **The session was ended on the phone.** Show `peer_reason` if present. No automatic retry; **Reconnect** is manual. |
| `-32022` cancelled | Silent: the user cancelled. Return to the previous screen. |
| `-32024` unsupported | **The phone's Setu app is out of date for this feature.** |
| `-32027` busy | Internal: back off and retry once. Never shown to the user. |

Replace the `-32015` / `-32016` text about "no token-update RPC" with: the token refresher (your OIDC adapter) writes the new Setu JWT atomically to the workspace's `--identity-file`. The daemon picks it up within 2 s, or the app calls `auth.set_token {token}` directly → `{subject, token_id?, expires_at}`. Nothing restarts and no session drops. A token for a different `subject` is rejected while sessions are live: stop the sessions first. Show "Signed in as a different user. End current sessions to switch." Watch for `token_updated` events, and for `error` events from a bad identity file.

Policy time cap row: "The relay and both endpoints enforce `max_session_seconds` as a hard cap counted from the tunnel handshake. Rejoins do not extend it. No authoritative deadline is exposed (open item 3), so no countdown is shown."

### 2.5 J5 · Reconnect

Replace the gap paragraph with:

> Bind `path_down {session_id, reason, transport}`, `path_up {session_id, transport, outage_ms}` and `path_lost {session_id, reason, outage_ms}`. `fields.session_id` is the 16-hex **tunnel** id, and `event.session` is the client session (`s1`). A client session can carry several tunnels (one per adb TCP connection), so key the banner state by tunnel and roll up to the session. A tunnel emits at most one `path_down` per outage, then exactly one `path_up` or `path_lost`. A normal close emits nothing. 0 to 10 s after `path_down`: no UI. 10 to 90 s: amber holding banner. `path_up`: clear, and update the transport (it may switch, for example relay-wss to lan). `path_lost`: "Phone unreachable. Re-attach ADB when it's back." The outer `retrying` / `session_down` events still apply on top. On Android, read the per-session path from `sessions[].path` rather than `Online.path`, which holds only one path.

Also add a daemon lifecycle paragraph. The desktop starts `setu-daemon --listen 127.0.0.1:0 …` and reads the single `daemon_ready` JSON line from stdout (`listen`, `token_file`, `pid`, `version`). It keeps one events connection and one control connection, and uses unique request ids. Requests now run concurrently (128 in flight per connection), so a connect can be cancelled with `session.cancel {request_id}`.

### 2.6 Notification conflict to resolve

JOURNEYS J2 and P06 say `VISIBILITY_SECRET`, with no code "in either notification variant". SDK 4.4 recommends `VISIBILITY_PRIVATE` plus a public version built from `SetuNotifications.content(...).publicText`, where `text` may contain the code on an unlocked phone. Pick one. My recommendation is to keep the stricter spec. Use `SetuNotifications.content` for wording, put `publicText` in both the private and public versions, and keep `VISIBILITY_SECRET`. The code then appears only inside the app. Write this explicitly into A09, or a builder will copy the SDK's example and fail P06.

### 2.7 Prototype fixtures to update

- Desktop: the transport strip gets real `path_*` fixtures; the "Rejoin stage · Integration preview" selector becomes event-driven fixtures; the time-limit banner is replaced by a `-32025` end state; add `-32025`, `-32026` and `-32024` scenarios; the pair dialog gets a cancel button bound to `session.cancel`.
- Android: the host screen gets a sessions list (peer, transport, path, End); the notification preview shows `publicText` only; add a "peer ended from phone" scenario.

---

## 3. P01–P17 against v1.1.0, plus missing tests

| ID | Status | Change |
| --- | --- | --- |
| P01 | OK | none |
| P02 | OK | none |
| P03 | OK | none |
| P04 | OK | none |
| P05 | **Rewrite** | Given Android 11+ and a paired device, when the user submits a 6-digit system code (and optionally a port), then the desktop calls `session.pair_adb` once with exactly those params. `paired:true` → show "Debugger paired" and enable **Connect ADB**. `-32023` → keep the form, ask for a fresh code. `-32024` → "update the phone". The code never appears in logs, diagnostics, crash reports or persisted state. |
| P06 | **Clarify** | Add "built from `SetuNotifications.content().publicText`; `text` is never posted". |
| P07 | OK | Add: a policy containing other devices' grants is scoped before use (SDK does this; the app must not cache the unscoped JSON). |
| P08 | **Rebind** | Corporate presence comes from `devices.presence`. Fresh is a poll under 60 s old. A revoked device shows offline. Solo stays unknown. |
| P09 | **Rebind** | Transport comes from `path_*` events, else audit `session_start`, else "Path unknown". Never from `devices.presence.transport`. |
| P10 | **Rewrite** | Phone lists `sessions` with label, transport and path. **End** calls `endSession(id)` and returns `true`. The desktop shows the `peer_closed` end state and does not retry. The label is shown as unverified. Stop hosting clears the list. |
| P11 | **Extend** | Add `-32022` (silent), `-32024`, `-32025`, `-32026`, `-32027` (internal retry). |
| P12 | **Rewrite** | Rotation via the identity file or `auth.set_token`: live sessions keep running, `token_updated` is received, and no daemon restart happens. A different-subject token with live sessions → rejected, old token stays, user is told to end sessions. A malformed file → `error` event, old token stays. |
| P13 | **Narrow** | With no `expires_at` signal, no warning or timer appears. On `-32025` or `session_expired`, show the end state with a one-click re-auth Reconnect and no auto-retry. |
| P14 | **Rebind** | Drive it with `path_down`, `path_up` and `path_lost` keyed by tunnel id. Recovery at 9 s never shows UI; at 50 s it shows holding then clears; past 90 s it shows `path_lost`. `path_*` for a stopped session or stale tunnel is ignored. A denial overrides. |
| P15 | OK | none |
| P16 | **Clarify** | Relay, pin and proxy are daemon start flags. Changing them restarts that workspace's daemon after a confirmation that names the live sessions it will end. |
| P17 | OK | Add: closing the window keeps the daemon process; **Quit** stops it. |

New tests:

| ID | Given and when | Then |
| --- | --- | --- |
| P18 | The app starts its workspace daemon; another daemon already serves that state dir; the daemon crashes | Reads `daemon_ready`, authenticates with `token_file`; attaches to the existing daemon instead of starting a second writer; restarts with backoff after a crash and re-lists sessions. |
| P19 | A `session.connect` to an offline device is pending and the user presses Cancel | `session.cancel {request_id}` → the connect resolves with `-32022`, the UI returns to the device list, and `session.list` shows no orphan. |
| P20 | A v1.1 desktop and a v1.0 phone agent | `pair_adb` → `-32024` copy; no phone session UI is promised; connect and attach still work. |
| P21 | The events subscriber receives `events.dropped {count}` | The store resyncs `session.list` (and `devices.presence` in corporate) before applying further events. No stale "connected" remains. |
| P22 | A corporate desktop connects with `--label "alice"` while its token subject is "bob" | The phone shows the label as unverified. Once the SDK exposes a verified subject, it shows "bob". |

---

## 4. Implementation assumptions

The repos are still wireframes, so the tickets fix a stack. Change it once, here, if you disagree:

- **Desktop:** Tauri v2. The Rust native core lives in `src-tauri/`, and the TypeScript UI in `src/` (React + Vite). Test tools are `cargo test` for Rust and Vitest + Testing Library for the UI. The UI reaches the daemon only through Tauri commands, mirroring the prototype's `window.setuDesktopRpc(method, params)` hook. `setu-daemon` v1.1.0 is bundled as a Tauri sidecar per OS and arch.
- **Android:** Kotlin, Jetpack Compose, minSdk 29. Modules are `:app`, `:core:setu` (SDK adapter), `:core:readiness` and `:feature:*`. Depend on `setu-android-1.1.0.aar` from a Maven repo. Tests use JUnit 4/5, Turbine and Robolectric for Android-framework units; instrumented tests are kept to the service.
- **Testing seam for the Android SDK:** `SetuManager` has an internal constructor, so don't mock it. Build a real one with `SetuManager.Builder(ctx).agentLauncher(FakeAgentLauncher).policyProvider(FakePolicyProvider).scope(testScope)`. `FakeAgentLauncher` returns a process whose stdout replays agent JSON lines (`online`, `pairing_code`, `session_open`, `path_down`…), so the real SDK reducers run in tests. Wrap it behind your own `SetuHost` interface for ViewModel tests.
- **Testing seam for the desktop:** `FakeDaemon` is an in-process JSON-RPC 2.0 line server in Rust test support, plus a TS fake of the Tauri command bridge. It scripts responses, delays, errors and events. `FakeAdbServer` speaks the `host:track-devices-l` protocol.
- **Every ticket:** write the listed P-tests first (red), implement until green, and leave no other behaviour change. Each ticket is one PR.

---

## 5. Setu-Desktop tickets (in order)

### DT-01 · JSON-RPC client core
- **Files:** `src-tauri/src/rpc/mod.rs`, `framing.rs` (newline framing, 1 MiB cap), `client.rs` (unique ids, a response map so out-of-order replies match, a notification channel), `errors.rs` (`data.kind` → `SetuError` enum for −32001 and −32010 to −32027, unknown kind → `Denied(raw)`), `src-tauri/tests/support/fake_daemon.rs`.
- **Tests first:** P11 (mapping table, incl. −32022/−32024/−32025/−32026/−32027), framing edge cases (split lines, oversize line), out-of-order responses, `-32027 busy` → one backoff retry.
- **SDK binding:** `auth`, `version`, the error table in API_SPEC §2.3.

### DT-02 · Daemon supervisor and workspaces
- **Files:** `src-tauri/src/daemon/supervisor.rs`, `workspace.rs` (state dir per workspace: `<app-data>/setu/solo`, `<app-data>/setu/corp/<org-slug>`), `ready_line.rs`, `config.rs` (start flags), `src-tauri/tests/support/fake_setu_daemon.rs` (test binary). The sidecar entry moved out of this ticket (CODEBASE_MEMORY AD-6, AD-8).
- **Behaviour:** spawn `setu-daemon --listen 127.0.0.1:0 --state <dir> --relay <url> --label <name> --adb <path> [--relay-pin] [--proxy] [--mode corporate --identity-file <f> --policy <p>]`. Parse the one `daemon_ready` stdout line; read `token_file` in Rust only; `auth` on each connection; restart with backoff on exit; attach instead of spawning when a live daemon owns that state dir.
- **Tests first:** P18, P17 (process survives window close).
- **SDK binding:** daemon flags §2, `daemon_ready`, `auth`, `version`.

### DT-03a · App shell and UI scaffold
- **Files:** Tauri v2 app shell (`src-tauri/tauri.conf.json`, `build.rs`, `capabilities/`, `icons/`, `src/main.rs`, `src/app/`, single-instance plugin) starting the Solo supervisor and publishing its state; the `src/` scaffold (Vite, React, TS strict, ESLint, Prettier, Vitest) with one status strip. The daemon executable is resolved at runtime; bundling it as a sidecar is DT-17 (CODEBASE_MEMORY AD-8).
- **Tests first:** daemon state → UI status mapping (no secrets), daemon path and relay resolution, status strip rendering for every state.
- **SDK binding:** `version` (shown once Ready); supervisor `DaemonState`.

### DT-03b · Event hub and session store
- **Files:** `src-tauri/src/events/hub.rs` (dedicated events connection, `events.subscribe`), `src/state/sessionStore.ts` (reducer keyed by client session `s1…` and tunnel id), `src/state/clock.ts` (monotonic, injectable).
- **Tests first:** P21 (events that arrive during the `events.dropped` resync are held and applied only after `session.list` and, in Corporate, `devices.presence` return), P17 restore, out-of-order and stale-session events ignored (part of P14).
- **SDK binding:** `events.subscribe`, the `event` and `events.dropped` notifications, `session.list`, event types §1.5.

### DT-04 · Solo pairing form with cancel
- **Files:** `src/features/pair/codeFormat.ts`, `PairDialog.tsx`, `src-tauri/src/commands/session.rs`.
- **Tests first:** P02, P03, P19.
- **SDK binding:** `session.connect {pairing_code, timeout_ms}` → `SessionInfo`; `session.cancel {request_id}` → `-32022`; `-32013` → one combined message ("check the 10 digits, phone still hosting, a new code appears after 3 wrong tries"); `-32011` → unavailable.

### DT-05 · Local ADB adapter
- **Files:** `src-tauri/src/adb/track.rs` (`host:track-devices-l` to 127.0.0.1:5037, reconnect on adb server restart), `connect.rs` (`adb connect <adb_addr>`), `src-tauri/tests/support/fake_adb_server.rs`.
- **Tests first:** P09 (absent → unauthorized → offline → device; only an exact serial match counts).
- **SDK binding:** `SessionInfo.adb_addr`; `doctor` `adb` check for a missing binary → route to Diagnostics.

### DT-06 · Session card and status strip
- **Files:** `src/features/session/SessionCard.tsx`, `StatusStrip.tsx`, `transport.ts`.
- **Tests first:** P09 (transport source order: `path_*` → audit `session_start` → "Path unknown"; never `devices.presence.transport`), P17 disconnect.
- **SDK binding:** `session_up`, `listening`, `path_up.transport`, `audit` event `session_start.transport`, `session.stop {session_id}`.

### DT-07 · Path and rejoin banners
- **Files:** `src/features/session/rejoinMachine.ts` (per-tunnel state machine: idle → down(t0) → holding(≥10 s) → up | lost), `RejoinBanner.tsx`.
- **Tests first:** P14 (9 s no flicker, 50 s holding then clear, >90 s lost, denial overrides, stale tunnel ignored), transport switch relay-wss → lan updates the strip.
- **SDK binding:** `path_down`, `path_up`, `path_lost`, `retrying`, `session_down`.

### DT-08 · Devices list, forget and nicknames (solo)
- **Files:** `src/features/devices/DeviceList.tsx`, `DeviceDetail.tsx`, `src-tauri/src/store/nicknames.rs` (atomic JSON file per workspace, keyed by exact `device_id`; AD-14 replaced SQLite).
- **Tests first:** P08 solo part (presence unknown; nickname never alters the id), P17 forget (copy says it does not revoke on the phone).
- **SDK binding:** `devices.list`, `devices.forget {device_id}`, `session.connect {device_id}`.

### DT-09 · Tray and background
- **Files:** `src-tauri/src/app/tray.rs` (AD-1), `src-tauri/src/commands/quit.rs`, `src/app/windowLifecycle.ts`, `src/app/QuitConfirm.tsx`.
- **Note (2026-11-23):** daemon v1.1.0 has no shutdown RPC and `Supervisor::stop()` only kills a daemon this app spawned. Quit ends every session (`session.list` + `session.stop`), then stops the supervisor; an attached daemon stays up with no sessions.
- **Tests first:** P17 (close hides the window and keeps the daemon and session; restore returns to the same session; Quit stops the daemon after confirming that live sessions will end).
- **SDK binding:** `session.list` on restore, `session.stop`.

### DT-10 · Android 11+ debugger pairing
- **Files:** `src/features/pair-adb/PairAdbDialog.tsx`, `src-tauri/src/commands/pair_adb.rs`, `src-tauri/src/log/redact.rs`.
- **Tests first:** P05 (rewritten), P20, redaction test (the 6-digit code never reaches the log sink, the crash reporter or the store).
- **SDK binding:** `session.pair_adb {device_id, pairing_code, pairing_port?, timeout_ms?}` → `{paired, transport, output?}`; `-32023`, `-32024`; `adb_pair` event; `session.cancel`.
- **Note (2026-11-25):** the daemon decodes params strictly (unknown key → `-32602`), so never send `adb_path`; it uses its `--adb` flag. `output` is dropped. The `adb_pair` event is not forwarded, because the command result already carries it. The UI ships behind `VITE_SETU_ADB_PAIR=1` until the §7 device-lab gate passes.

### DT-11 · Diagnostics
- **Files:** `src/features/diagnostics/DiagnosticsPage.tsx`, `checks.ts` (unknown check names render generically).
- **Tests first:** P16 (fail, skip and a future check render detail and hint; no JWT, code or proxy credentials in the output).
- **SDK binding:** `doctor` → `{version, platform, ok, checks[{name,status,detail,hint}]}`.
- **Note (2026-11-25):** `doctor`'s network checks take up to ~20 s, so Rust wraps the call in a 30 s timeout. `redact()` gains URL-userinfo and JWT rules, and every doctor string passes through it in Rust. `status` stays a string, so future values render generically.

- **Review nit (2026-11-25, #39):** `redact()` masks 6-digit runs before the JWT rule, so a JWT whose signature holds a 6-digit run keeps the characters after it (for example `[redacted-jwt]******xyz`). Low impact, since a signature fragment is useless without the rest; fix by running rules 4 and 5 first (UK-05).

### DT-12 · Settings: relay, pin, proxy
- **Files:** `src/features/settings/ConnectionSettings.tsx`, `src-tauri/src/daemon/config.rs`.
- **Also (2026-11-22 audit, SCREENS D10):** the **Computer name** (`--label`) field. Until this ticket the label comes from `COMPUTERNAME`/`HOSTNAME`.
- **Tests first:** P16 clarification (validate the pin as 64 hex characters with optional colons; applying restarts only that workspace's daemon after naming the sessions it will end; never silently switches transport).
- **SDK binding:** daemon flags `--relay`, `--relay-pin`, `--relay-ca`, `--proxy`.
- **Note (2026-11-25):** settings live in `<solo state dir>/desktop-settings.json` (`store/settings.rs`), validated in Rust (`commands/settings.rs`). The proxy field rejects a user name or password, as the prototype does, so no credential is stored or crosses the bridge. Apply ends live sessions, then `Supervisor::restart_with(config)` respawns only a daemon this app spawned; an attached daemon gets "saved, restart Setu to apply". `--relay-ca` (file picker) is left for later.
- **Review (2026-12-05, #41):** one blocking bug, fixed by the reviewer in #42: `SettingsStore::load` re-validated with the stored relay as its own fallback, so a pin saved for the built-in `wss://` relay (empty relay field) failed `NeedsWss` at the next start and the whole file loaded as default (name, proxy and pin dropped, daemon unpinned). `load` now takes the fallback relay. Nit (UK-05): `SettingsPage.tsx` starts with a UTF-8 BOM. The manual check had no phone, so session ending on Apply is covered by tests only.

### DT-13 · This Computer's Audit Log
- **Files:** `src/features/audit/AuditPage.tsx`, `integrityBadge.ts`, `src-tauri/src/commands/audit.rs` (save to user-chosen path).
- **Tests first:** P15 (verified, unverified, tampered; warnings visible; a read error never shows Verified).
- **SDK binding:** `audit.verify` → `ChainStatus {valid, anchor, broken_at?, problem?, warnings?}`; `audit.report {format, since?, until?, include_events?}`; `-32021 audit_disabled` → "Audit is off for this workspace".
- **Note (2026-12-05):** the daemon's `--audit` default is `auto` (corporate only) and `DaemonConfig` passes no `--audit`, so in Solo this page shows the disabled state; a Solo audit toggle is a later product decision. Integrity is decided in Rust (`commands/audit.rs`, `integrity_of`). AD-15: no file picker yet; exports go to the Downloads folder as `setu-audit-<unix>[-tampered].<ext>`. The real-daemon e2e job gains an audit test (`--audit on`: verified, unverified without the key, tampered anchor).
- **Review (2026-12-06, #44):** no blocking bugs; merged as is. Nits for UK-05: the Coverage `<dl>` has no styling (labels and values stack), the "Report saved" line renders under the anchor card instead of under the heading, a failed `write_all` leaves a partial file in Downloads (remove it before returning `SaveFailed`), and warnings are keyed by text (duplicates collide).

### DT-14 · Corporate sign-in and token rotation
- **Done:** [#50](https://github.com/SumukhaK/Setu-Desktop/pull/50), review fixes [#51](https://github.com/SumukhaK/Setu-Desktop/pull/51). Profile validation (`wss` + pin), OIDC code+PKCE in the system browser, native `identity.public_key` → org token service → `auth.set_token` → atomic identity file, 2 s rotation, restart-based switch, typed `token_updated` (no `token_id`) and `identity_rejected`. #51 fixed a callback `%` panic, the 64 KiB streamed cap, P12 status retention on a rejected sign-in, and the save-failed notice. Manual fake-IdP/browser check pending.
- **Files:** `src-tauri/src/identity/{oidc,issuer_client,token_file,profile,rotation}.rs`, `src-tauri/src/commands/corporate.rs`, `src-tauri/src/store/workspace.rs`, `src-tauri/src/events/model.rs`, `src-tauri/src/app/mod.rs`, `src/features/corporate/{SignIn,WorkspaceSwitch,corporatePort}.tsx`, the shell/UI wiring and the e2e/CI build.
- **Boundary:** OIDC tokens and Setu JWTs stay in Rust. `SignIn.tsx` only asks native code to start SSO and learns of the rotation from the forwarded `token_updated` event; `auth.set_token` and `identity.public_key` are not callable from the UI (SCREENS "Prototype RPC boundary"). The page-visible `token_updated` carries `subject`/`expires_at` only; `token_id` is dropped at the bridge (AD-11).
- **Tests first:** P12 (rewritten), P01 (fresh install opens Solo; corporate entry is D01), D01 corporate entry, P11 `-32015`/`-32016` → SSO.
- **SDK binding:** `identity.public_key`, `--identity-file` watch (2 s), `auth.set_token {token}` → `{subject, token_id?, expires_at}`, `token_updated` event, `error` event on a bad file.
- **Out of scope here:** the org token service (backend ticket), corporate sign-out/revocation, and the managed Settings UI (D10).

### DT-15 · Corporate device directory
- **Done:** [#58](https://github.com/SumukhaK/Setu-Desktop/pull/58), no review round. CI green; reviewer re-ran UI gates (354 tests), Rust gates and the real-daemon e2e (4/4, including the corporate presence test) locally.
- **Prompt (2026-12-12).** Verified live against a v1.1.0 corporate relay + daemon: `devices.presence` lists every granted device sorted by id, offline ones as `{device_id, online:false, sessions:0}`; `sessions` counts every user's sessions to that device; no token → `-32010`, relay unreachable → `-32603` (not `-32011`); no presence event exists. The prompt drops `transport` and `connected_at` at the bridge (P08, P09) and refreshes on a 30 s poll, window focus and each hub resync epoch (P21).
- **Files:** `src/features/devices/CorporateDirectory.tsx`, `src/state/presenceStore.ts` (30 s poll, also on focus and `events.dropped`; a successful snapshot is fresh for under 60 s from receipt; an older, missing or failed snapshot shows **Last seen unknown**; never use `connected_at` as the clock).
- **Tests first:** P08 (rebound), P21 corporate resync.
- **SDK binding:** `devices.presence` → `{devices:[{device_id, online, connected_at?, transport?, sessions}]}`; `session.connect {device_id}`.

### DT-16 · Corporate recovery and end states
- **Done:** [#60](https://github.com/SumukhaK/Setu-Desktop/pull/60), no review round. CI green; reviewer re-ran the UI gates, Rust gates and the real-daemon e2e (5/5, including `real_daemon_corporate_recovery`: no_grant, unavailable, connected, then revoked through the relay admin API) locally.
- **Prompt (2026-12-12).** Verified live against a v1.1.0 corporate relay: `session.connect {device_id}` with no token → `-32010`, an ungranted device → `-32017`, a granted offline device → `-32011`, a revoked device or user → `-32014`. From source, `-32016` comes from a relay reason containing `expired` and `-32015` from other token reasons; `-32018` is never sent to a desktop in v1.1.0 (the device emits a local `blocked` event and stays offline). The prompt adds the five connect outcomes, an SSO action for credential problems, the corporate session-cap copy, P13 (no countdown) and a read-only corporate label line (P22 desktop half).
- **Note (2026-11-22 audit):** UK-03 ships the Solo half of the end states (`peer_closed`, `session_expired`, abnormal `session_down`, manual **Reconnect**). DT-16 extends that notice with the corporate codes and SSO routing; it does not rebuild it.
- **Files:** `src/features/corporate/RecoveryPanel.tsx`, `endStates.ts`.
- **Tests first:** P11 (extended), P13 (no T−5 warning without an authoritative session deadline, which v1.1.0 does not provide; a credential `expires_at` never triggers it), P10 desktop half (`-32026` / `peer_closed` → "ended on the phone" with `peer_reason` when present, no retry), P22 desktop label setting (the phone shows it under **Connected as (unverified)**).
- **SDK binding:** `-32014`, `-32015`, `-32016`, `-32017`, `-32018`, `-32025`, `-32026`; `session_expired` and `peer_closed` events.

### DT-17 · Packaging and daemon sidecar
- **Done:** [#63](https://github.com/SumukhaK/Setu-Desktop/pull/63), reviewer fix [#64](https://github.com/SumukhaK/Setu-Desktop/pull/64): the maintainer's Windows host is `x86_64-pc-windows-gnu`, missing from the pin, so `npm run bundle` failed there. #64 adds that triple (same windows/amd64 bytes and digest) and removes a partial temp file when `go build` fails. CI proved the pinned digest on a Windows host and the `.deb` contents; the builder's NSIS install started the bundled daemon and reached Ready.
- **Prompt (2026-12-12).** Verified: v1.1.0 has no daemon release assets, so the sidecar is built from the pinned SDK commit (`921aded…`); the pure-Go build (`CGO_ENABLED=0 GOTOOLCHAIN=go1.24.7 -trimpath -buildvcs=false -ldflags="-s -w"`) is byte-reproducible, so each triple's SHA-256 is pinned. `externalBin` in `tauri.conf.json` would break plain `cargo` gates, so an overlay config is passed only to `tauri build`. A test `.deb` put `setu-daemon` next to `setu-desktop` (no runtime path change needed) but also shipped the three `fake-*` test binaries; `required-features = ["test-support"]` plus a self dev-dependency keeps them out while `cargo test` still builds them.
- **Files:** `src-tauri/tauri.conf.json` (`bundle.externalBin: ["binaries/setu-daemon"]`), a fetch script that downloads and checksums the `setu-daemon` v1.1.0 release binary per target triple into `src-tauri/binaries/` (not committed), daemon path resolution switched to the sidecar location.
- **Tests first:** checksum mismatch fails the fetch; the bundled app resolves the sidecar path on each OS (CI matrix or documented manual check).
- **SDK binding:** none (release assets of `SumukhaK/Setu` v1.1.0).

### DT-18 · Corporate sign-out, Corporate Settings and recovery messages
- **Sign-out:** **Sign out** on the Corporate Workspace page asks first when sessions are live. Native code stops the refresh timer, ends the sessions, empties the identity file and restarts the daemon, because v1.1.0 has no RPC that clears a token held in memory. An attached daemon keeps its token until it stops, and the page says so (`signed_out_not_owned`).
- **Settings:** the page is also shown in Corporate. Only the computer name can be changed there; relay, pin and proxy are replaced by a "Managed by your organization" card, and `settings_apply_label` accepts nothing else.
- **Messages:** the J4 copy, a banner for a rejoin the relay refused (access removed), and **Open Diagnostics** when adb is missing.
- **Refresh:** each token refresh asks for the daemon running at that moment, so it still works after a restart.

### DT-19 · Saved devices on the Workspace page
- The Workspace page shows the device list (Solo) or the granted devices (Corporate, signed in), so connecting again doesn't need the Devices page. Shown only while the daemon is Ready.

### DT-20 · Relays with a private certificate authority
- An optional CA file (PEM) for a `wss` relay, passed as `--relay-ca`, in Solo Settings and as `relay_ca` in the corporate profile. Checked when applied; a file that later disappears must not reset the other settings.

### DT-21 · Audit log: choose the folder, and audit in Solo
- **Choose folder** beside the Downloads export, with the same file names and the same `-tampered` mark. A Solo setting, off by default, that starts the daemon with `--audit on`.

## 5a. Upkeep tickets (2026-11-22 audit)

Found by the audit of main @ `641d0a3` (DT-01..DT-07) against these tickets, `JOURNEYS.md`, `SCREENS.md`, the prototype and Setu-SDK v1.1.0. The audit also ran the merged Rust core (supervisor, event hub, pairing, stop) against a real `setu-daemon` v1.1.0, relay and phone agent built from tag `v1.1.0`:
- pairing by code worked, and so did tunnel bytes
- a 4 s relay outage gave `path_down` then `path_up` on the same tunnel (`relay-tcp`, `outage_ms` 5114)
- `session.stop`, `devices.list` and `devices.forget` behaved as specified

Two spec facts were corrected from that run: `JOURNEYS.md` J5, and the DT-08 prompt's `devices.forget` reply. Same rules as DT tickets: tests first, one PR each, gates green.

### UK-01 · CI and real-daemon smoke test
- **When:** right after DT-08 merges, before DT-09. Every later ticket then gets Linux and Windows gates and one real-SDK check per PR instead of the reviewer's manual re-run.
- **Files:**
  - `.github/workflows/ci.yml`:
    - an ubuntu job (installs `libwebkit2gtk-4.1-dev`) and a windows-latest MSVC job, each running every npm and cargo gate
    - an `e2e` ubuntu job that checks out `SumukhaK/Setu` at `v1.1.0` (a read token secret if that repo is private), runs `go build ./cmd/setu ./cmd/setu-daemon`, and runs the smoke test
  - `src-tauri/tests/e2e_real_daemon.rs`.
- **Tests first:** `e2e_real_daemon.rs` returns early (passes) unless `SETU_E2E_BIN_DIR` is set. With it set, it:
  1. starts `setu relay` and `setu device --adbd <in-test echo server>` on free loopback ports
  2. starts the Solo `Supervisor` with the real daemon, then `events::start`
  3. pairs with `connect_with_code` using the agent's `pairing_code` line
  4. sends one 24-byte ADB `CNXN` header through `adb_addr` and reads the same 24 bytes back (the agent frames ADB packets, so raw bytes do not echo)
  5. kills the relay for 4 s and restarts it, then asserts the hub forwarded `path_down` then `path_up` for one tunnel id and that bytes still echo
  6. calls `stop_session`, then asserts `session_down` and `devices.list` length 1
- **Out of scope:** packaging (DT-17), corporate mode.

### UK-02 · App shell: navigation rail, pages and styling
- **When:** after UK-01, before DT-09. DT-09 puts **Move to tray** on the Workspace page, and DT-10 to DT-13 each add a page, so the rail must exist first. Today every screen is one unstyled column, and no DT ticket owns the SCREENS.md "Relay sidebar" layout.
- **Files:**
  - `src/app/Shell.tsx`: a rail with **Workspace** and **Devices** only; each later ticket adds its own item: Audit log DT-13, Diagnostics DT-11, Settings DT-12. View state lives in `App`, with no router, and `aria-current` marks the current page.
  - `src/app/WorkspacePage.tsx`: daemon strip, session cards, **Pair new device**.
  - `src/app/DevicesPage.tsx`: the DT-08 `DeviceList`.
  - `src/styles/app.css`, ported from the prototype's `styles.css` tokens and layout, imported once by `main.tsx`.
  - `src-tauri/tauri.conf.json`: add `app.security.devCsp` allowing inline styles **in dev only**; the production CSP stays `style-src 'self'`.
- **Tests first:**
  - Switching pages keeps live sessions and the pending pair dialog state, because the hooks stay in `App`.
  - Only implemented pages appear in the rail.
  - The status strip stays visible on both pages.
- **Out of scope:** the workspace switcher (D01 Corporate entry, DT-14), tray (DT-09).

### UK-03 · Solo end states and Reconnect
- **When:** after UK-02, before DT-09. It needs DT-08's connect-by-id. Today the store collects `ended` sessions but nothing renders them, so pressing **End** on the phone (`peer_closed`) or a dropped session makes the card vanish without a word. SCREENS D07 and P10 need a notice.
- **Files:**
  - `src/state/sessionStore.ts`: `EndedSession` gains `peerReason: string | null` from `peer_closed.peer_reason`.
  - `src/features/session/EndedNotice.tsx` and its test.
  - `App`/`WorkspacePage` wiring.
- **Tests first:**
  - Each ended session shows one notice, with **Dismiss**:
    - `peer_closed` → "Ended on the phone" plus `peer_reason` when present, with no automatic retry
    - `session_expired` → "Session time limit reached"
    - abnormal `session_down` → "Connection to the phone ended unexpectedly"
    - a normal close shows nothing
  - **Reconnect** calls DT-08's `connect(deviceId)` and is hidden when `deviceId` is null or there's no `devicesPort`. A notice whose device has a live session again hides on its own (decided at prompt time, 2026-11-23).
- **Out of scope:** corporate codes `-32014`..`-32018` and SSO (DT-16).

### UK-04 · Robustness nits
- **When:** before DT-10. DT-10 adds the redaction layer and reworks pairing flows, so it should start from a clean base.
- **Files:** `src/features/pair/PairDialog.tsx`, `src/features/devices/DeviceList.tsx`, `DeviceDetail.tsx`, `src/features/session/RejoinBanner.tsx`, `src-tauri/src/events/hub.rs`, `src-tauri/src/app/tray.rs`, `src-tauri/build.rs`, `src/App.tsx`, plus the matching tests.
- **Tests first:**
  1. A rejected `invoke` in `PairDialog` shows "Couldn't reach the Setu service. Try again." and re-enables Connect. Today it sticks on "Connecting…". The same applies to `DeviceList`'s `list()` (show the list error with Refresh) and `DeviceDetail`'s `setNickname()` (show the save error); both are DT-08 nits.
  2. If `RejoinBanner`'s timeout fires 1 ms before `since + 10 s`, it re-arms and holding still appears. Add the redraw tick to the effect deps.
  3. The hub emits `Unavailable` once per loss, not on every 1 s failed retry (`hub.rs` connect, subscribe and list error paths).
  4. `build.rs` finds `WebView2Loader.dll`'s target dir by walking `OUT_DIR` ancestors to the directory named `$PROFILE`, not a fixed 4 levels, so older Cargo layouts work.
  5. `PairDialog` unmounts on a page switch, so a typed code or a pending connect is lost; only the open flag survives (UK-02 review nit). Keep the dialog's draft in App, or block navigation while a connect is pending.
  6. The tray's left click restores the window without also opening the menu (`show_menu_on_left_click(false)`; DT-09 review nit).
  7. A rejected `app_quit` invoke resets the UI quit guard and shows "Couldn't quit Setu. Try again." (DT-09 review nit).
- **Out of scope:** behaviour changes beyond these seven.

---

### UK-05 · Small review nits (DT-10, DT-11, DT-12, DT-13)
- **Done:** [#46](https://github.com/SumukhaK/Setu-Desktop/pull/46) — redact URL/JWT-first, pairing-port hint, Settings BOM, Coverage detail-list, export result under the heading, index-keyed warnings, partial-export cleanup. No review round.
- **When:** any time after DT-12; small, one PR.
- **Files:** `src-tauri/src/log/redact.rs`, `src/features/pair-adb/PairAdbDialog.tsx`, `src/features/settings/SettingsPage.tsx`, the DT-13 files in item 4, plus the matching tests.
- **Tests first:**
  1. `redact()` runs the URL-userinfo and JWT rules before the pairing-code, 6-digit and JSON rules, so `eyJa.eyJb.abc123456xyz` becomes exactly `[redacted-jwt]` (DT-11 review nit).
  2. The pairing-port field shows the hint "Leave empty to let the phone find it." (DT-10 review nit).
  3. Remove the UTF-8 BOM at the start of `SettingsPage.tsx` (DT-12 review nit; no test needed).
  4. DT-13 nits: style the Coverage `<dl>` as a two-column grid, show the export result under the page heading, delete a partly written export before returning `SaveFailed`, and key warnings by index (`src/features/audit/AuditPage.tsx`, `src-tauri/src/commands/audit.rs`, `src/styles/app.css`).

### UK-06 · Upkeep pass: dead code and duplicate writers
- **Done:** [#56](https://github.com/SumukhaK/Setu-Desktop/pull/56), no behaviour change. Scanned the UI with knip (repo and `--production`), port-method and CSS-selector usage, and the Rust crate by demoting every `pub` to `pub(crate)` with `app::run` as the only entry. Changes: `store::write_json_atomic` replaces four temp+sync+rename copies; `TokenInfo.token_id` (parsed, never read) and `CorporateProfile::identity_file` (never called) removed; re-exports no caller used dropped; test env guards use a named `_lock` field instead of `#[allow(dead_code)]`.
- **Test fix:** `tests/corporate_commands.rs` `free_port()` released its `:0` port before `sign_in` bound it, so a parallel test could take it (failed gates-windows once). It now hands out distinct ports below every OS ephemeral range.

### UK-07 · Flaky corporate tests and DT-15/DT-16 nits
- **Done:** [#71](https://github.com/SumukhaK/Setu-Desktop/pull/71). Flake A: `watch::Sender::send` drops the value when nobody has subscribed, so the supervisor lost `Ready` and the `RpcClient` inside it; every state is now published with `send_replace`. Flake B: `sign_in` takes a pre-bound test listener and `free_port()` is gone. Four nits fixed; the Solo corporate copy and the startup-only label stay as won't-fix.
- **Prompt issued 2026-12-14.** Root-cause first with a 40-run parallel stress loop (0 failures required after the fix). Leads for flake A: `watch` coalescing can hide a short-lived `Ready`, or something ends the attached connection right after `auth`. Flake B is removed by handing `sign_in` a pre-bound test listener (then `free_port()` goes). Nits: fix four; leave the Solo corporate copy and the startup-only label as won't-fix.
- **Found in the DT-15 review (2026-12-12), present on `develop` before DT-15:** `tests/corporate_commands.rs` `stopping_after_an_attached_switch_leaves_the_daemon_reachable` fails about 1 in 15 local runs and only when run in parallel. Instrumented: the FakeDaemon receives the attach `auth`, then the attached connection ends at once, the supervisor restarts (attach then sees a closed one-connection FakeDaemon) and the watch never shows `Ready { attached: true }`. Root-cause the early connection end (FakeDaemon or supervisor) before changing the test. Also seen once on gates-windows: a sign-in test returned something other than `invalid_token`, likely the `free_port()` release-then-bind race (a UK-06 attempt to fix it with a fixed port range did not lower the rate and stays in place).
- **DT-15 nits:** `DevicesPage` computes the corporate condition twice; the `presenceStore` "four fields" test cannot fail; `device_presence_with_timeout` is public only for tests.
- **DT-16 nits:** a failed Reconnect renders its `RecoveryPanel` as a second `role="alert"` beside the ended notice instead of inside it; Solo `outcomeMessage` gained copy for the corporate-only outcomes (unreachable in Solo, harmless); `CorporateStatus.label` is set only at startup, so a label saved in Settings shows after the restart that applies it.

## 5b. Bugfix tickets (from GitHub issues)

Filed from open issues on 2026-12-12 and triaged against `develop` @ `aed194e`. Each PR closes its issue (`Fixes #N` in the body).

### BF-01 · Lost banner stays after ADB reattaches
- **Done:** [#66](https://github.com/SumukhaK/Setu-Desktop/pull/66), no review round. `rejoinViewOf(..., attachedSince)` skips a lost tunnel once ADB turns attached after the loss; `RejoinBanner` tracks the transition with render-time state. Known limit: if ADB drops again, the old lost tunnel can show until the next attach (a clean fix needs an SDK tunnel-opened event, §7). Issue #55 closes when `develop` reaches `main`.
- **Issue:** [#55](https://github.com/SumukhaK/Setu-Desktop/issues/55). Steps: POCO F1, Android 10, local relay. Stop hosting on the phone for a few minutes, then start it again. The desktop session stays live, Local ADB shows attached and `adb shell` works through the tunnel, but the session card still says "The phone is unreachable. ADB will need to reattach when it's back."
- **Root cause (traced in code; the builder confirms it with the test below before the fix):**
  - An outage longer than the 90 s rejoin window ends tunnel T1 with `path_lost` and closes that adb connection (API_SPEC §1.5).
  - The reattach (`adb connect` to the same session address) opens a **new tunnel** T2.
  - The SDK sends path events only for an outage on an existing tunnel: "at most one `path_down` per outage, followed by exactly one `path_up` or `path_lost`", and a fresh tunnel sends none. Solo has audit off (DT-13), so no `audit_session_start` arrives for T2 either.
  - `features/session/rejoinMachine.ts::rejoinViewOf` clears a `lost` tunnel only when a later `path_up` arrives on some tunnel, and `sessionStore` ignores further events for a lost tunnel. So nothing can ever clear the banner.
- **Fix:**
  - The lost view ends once local ADB for that session becomes **attached** after the lost was recorded. Use `attachmentOf(session.adbAddr, adb) === "attached"`.
  - Require a transition seen after the lost: not-attached → attached. A stale `device` row from before the outage must not hide a fresh lost.
  - Keep the rule pure (`rejoinMachine`, with the attachment and its observed time passed in) rather than adding state to `RejoinBanner`.
  - A later `path_up` still clears the banner as today, and Dismiss is unchanged.
- **Files:** `src/features/session/{rejoinMachine.ts,RejoinBanner.tsx}` and their tests; `SessionCard.tsx` only if a prop must pass through.
- **Tests first:**
  - lost, then ADB attached (transition) → no banner;
  - lost while ADB was already attached and never dropped → banner stays;
  - lost, then a `path_up` on another tunnel → no banner (regression);
  - holding text and Dismiss unchanged;
  - P14 stays green.
  - An optional real-daemon e2e (lost then reattach) is welcome if the rejoin window can be shortened; otherwise give manual evidence on the phone.
- **Out of scope:** auto `adb connect` after a lost, and any SDK change (a "tunnel opened" event would be an SDK ask, §7).

### BF-02 · Windows GNU dev build setup and check
- **Done:** [#68](https://github.com/SumukhaK/Setu-Desktop/pull/68), reviewer fix [#69](https://github.com/SumukhaK/Setu-Desktop/pull/69): `dev.mjs` defaulted `fileExists` to an async function while `preflight` is synchronous, so the existence check could never fail; #69 uses `fs.existsSync` and tests the real default. Builder ran both manual checks on a Windows GNU machine (remediation without MinGW; app starts with `SETU_MINGW_BIN`). Issue #53 closes when `develop` reaches `main`.
- **Issue:** [#53](https://github.com/SumukhaK/Setu-Desktop/issues/53).
  - Setup: Windows 10 with the GNU Rust toolchain (`x86_64-pc-windows-gnu`).
  - Failure: `npm run tauri dev` fails at the final link (`cannot find -lmingwex`, `-lgcc`, `crtend.o`, …). rustup's self-contained `ld.exe` resolves first and has no MinGW runtime libraries.
  - Workaround: prepending a full WinLibs `mingw64\bin` to `PATH` fixes it.
  - CI never sees this, because `gates-windows` uses MSVC.
  - This is a developer setup gap, not product code. `build.rs` already handles the GNU WebView2Loader copy.
- **Fix:**
  1. Add a README "Windows development" section:
     - MSVC is recommended and matches CI: VS Build Tools "Desktop development with C++", then `rustup default stable-x86_64-pc-windows-msvc`.
     - The GNU alternative: WinLibs UCRT/POSIX/SEH, `mingw64\bin` on `PATH`, then check with `gcc --version` and `where ld`.
     - The non-fatal `.rsrc merge failure: multiple non-default manifests` warning is expected on GNU.
  2. **Prompt decision (2026-12-14):** a Node launcher replaces the suggested `scripts/dev.ps1`, so the check is testable on both CI runners with the existing `test:scripts` hook (DT-17) and needs no PowerShell. Add `scripts/dev/preflight.mjs` (pure: `(hostTriple, gccPath, mingwexPath) → ok | {remediation}`) and `scripts/dev/dev.mjs` (probes `rustc -vV`, prepends `SETU_MINGW_BIN` on `*-windows-gnu`, runs the preflight, then launches the local Tauri CLI `dev`), with `"dev:desktop": "node scripts/dev/dev.mjs"`. On GNU, `gcc -print-file-name=libmingwex.a` prints the bare name when the library is missing (checked on a Linux gcc), so "resolves" means an absolute path that exists.
  3. Fix the README intro, which still says "Browser wireframes", and the "plain library for now" line in "Build the native core".
- **Files:** `README.md`, `scripts/dev/{preflight.mjs,dev.mjs,preflight.test.mjs}`, `package.json`.
- **Tests first:** `node:test` cases for the preflight (MSVC/Linux/macOS hosts → ok with no gcc probe; GNU with no gcc, with gcc but a bare `libmingwex.a`, or with a missing path → the remediation text; GNU with both → ok) and for the `SETU_MINGW_BIN` PATH prepend. Manual: a fresh GNU shell without MinGW prints the remediation instead of the linker dump; with WinLibs, the app starts.
- **Out of scope:** a Windows GNU CI job; switching CI off MSVC.

### BF-03 · Installed Windows app opens console windows
- **Done:** [#73](https://github.com/SumukhaK/Setu-Desktop/pull/73).
- **Found:** 2026-12-23 audit of `develop` @ `f7370b0`, by reading the code. `gates-windows` confirms a plain spawn gets a window and the fixed ones don't.
- **Root cause:** the release binary is a GUI program (`windows_subsystem = "windows"`), so it has no console. `setu-daemon.exe` and `adb.exe` are console programs, and `supervisor.rs::spawn_once` and `adb/connect.rs::adb_connect` start them with no creation flags. Windows then gives each one its own visible console. The daemon's stays open for its whole life, and closing it kills the daemon and every session. `tauri dev` hides this because the children share the terminal.
- **Fix:** one helper sets `CREATE_NO_WINDOW` on both spawns on Windows. Not `DETACHED_PROCESS`: the daemon runs `adb` itself for `session.pair_adb`, and a child of a process with no console at all would get a new visible one.
- **Tests first:** on Windows, a child started through the supervisor and one started through `adb_connect` report no console window (`gates-windows` runs them).

### BF-04 · Connect ADB needs adb on PATH and a running ADB server
- **Done:** [#74](https://github.com/SumukhaK/Setu-Desktop/pull/74).
- **Found:** same audit. Two dead ends on a computer where Android Studio is installed but nothing has run `adb` yet:
  - `resolve_adb_path` tries only `SETU_ADB_PATH` and `PATH`. Android Studio does not put `platform-tools` on `PATH`, so **Connect ADB** answers "weren't found".
  - With no ADB server running, the session card says "ADB server isn't running" and hides **Connect ADB**, although `adb connect` starts the server itself.
- **Fix:** resolve `SETU_ADB_PATH`, then `adb` on `PATH`, then `platform-tools` under `ANDROID_HOME`, `ANDROID_SDK_ROOT` and the default SDK folder of each OS. Pass a path found outside `PATH` to the daemon as `--adb`, so Diagnostics and `session.pair_adb` use the same one. Show **Connect ADB** when the server is down. The watcher still never starts a server by itself.
- **Tests first:** the resolution order; the daemon config carries the resolved path; `server_down` shows **Connect ADB** and calls connect once.

### BF-05 · First run without a relay is a dead end
- **Done:** [#74](https://github.com/SumukhaK/Setu-Desktop/pull/74).
- **Found:** same audit. An installer built without `SETU_RELAY_URL` opens on "No relay configured" with no way forward on the page, and **Pair new device** can only fail. After the user finds Settings and saves a relay, nothing starts until they quit from the tray and open Setu again.
- **Fix:** the Workspace page links to Settings while the status is `not_configured` and disables **Pair new device**. Saving a first relay restarts the app the way a workspace switch does (no supervisor exists, so no session can be lost). Pairing dialog, seen in the same run: focus the code field on open and submit with Enter.
- **Tests first:** the link and the disabled button; the apply outcome for no supervisor with and without an effective relay.

### BF-06 · An old end notice returns after a later Disconnect
- **Done:** [#75](https://github.com/SumukhaK/Setu-Desktop/pull/75).
- **Found:** 2026-12-23 on Windows with a POCO F1. End a session on the phone, reconnect, then press **Disconnect** on the desktop: the page says "The session was ended on the phone. Reason: ended_on_device".
- **Root cause:** `App` only hid an ended notice while its device had a live session. When the later session closed normally the filter let the old notice through again. Dismissals were also keyed by session id, which restarts at `s1` with the daemon, so a dismissal could hide a later session's notice.
- **Fix:** the store drops a device's ended sessions as soon as it has a live one; dismissals use the id plus the end time.

### BF-07 · Clearing the relay keeps the old one running
- **Done:** [#76](https://github.com/SumukhaK/Setu-Desktop/pull/76).
- **Found:** 2026-12-23 on Windows. Clearing the relay in Settings and pressing **Apply and restart** says "They apply the next time Setu starts", and the service keeps using the old relay.
- **Root cause:** with no relay there is no daemon config, and `apply_settings` returned `SavedForNextStart` before looking at the running supervisor.
- **Fix:** end the sessions (the page already asks first), stop the daemon this app started and relaunch into the no-relay page. An attached daemon still gets `SavedNotOwned`.

### BF-08 · Corporate can't be opened on a fresh install
- **Found:** 2026-12-23 in the real app. With a corporate profile and no Solo relay, choosing the organization says "Couldn't switch workspaces".
- **Root cause:** `workspace_switch` needed a daemon to list sessions, and with no relay none is running.
- **Fix:** no running daemon means no sessions, so the switch goes ahead. A daemon that is running but doesn't answer still blocks it. The picker also showed the organization's name in Solo; it now says "Solo".

### BF-09 · A service left over from a crash can't be restarted or stopped
- **Found:** 2026-12-23. If the app is killed, its daemon keeps running and the next start attaches to it. Settings then says "quit Setu and open it again", but quitting never stops an attached daemon, so the change is never applied.
- **Fix:** only the app writes `desktop-daemon.json`, so an attached daemon is one of ours. Restart, sign-out and Quit now stop it, once the recorded pid proves to run the daemon program (file name check; on Windows through the same open handle). Anything else is still left alone and reported as `NotOwned`. Attaching after a crash is unchanged, so live sessions survive it.

## 6. Setu-mobile tickets (in order)

### AT-01 · Project scaffold and SDK test seam
- **Files:** `settings.gradle.kts`, `gradle/libs.versions.toml` (`setu-android:1.1.0`), `app/build.gradle.kts` (`packaging { jniLibs { useLegacyPackaging = true } }`), `core/setu/src/main/.../SetuHost.kt` (interface), `SetuManagerHost.kt`, `core/setu/src/test/.../FakeAgentLauncher.kt`, `FakePolicyProvider.kt`.
- **Tests first:** P01 (a fresh install starts solo with no account or approval UI), a smoke test that a scripted `online` and `pairing_code` reach `connectionState`.
- **SDK binding:** `SetuManager.Builder(...).agentLauncher().policyProvider().scope()`, `connectionState`, `policyStatus`.

### AT-02 · Hosting foreground service and notification
- **Files:** `app/src/main/.../service/HostingService.kt` (`foregroundServiceType="specialUse"` plus `PROPERTY_SPECIAL_USE_FGS_SUBTYPE`), `service/HostingNotification.kt`, `AndroidManifest.xml`.
- **Behaviour:** the only caller of `SetuManager.initialize`, `start`, `stop` and `refreshPolicy`. Registers `ACTION_APPLICATION_RESTRICTIONS_CHANGED` → `refreshPolicy()` + `start()`. Builds the notification from `SetuNotifications.content(state, sessions)` using `publicText` for both variants, with `VISIBILITY_SECRET` (section 2.6).
- **Tests first:** P06 (clarified), P17 (stop hosting clears the notification and sessions).
- **SDK binding:** `SetuManager.initialize`, `start`, `stop`, `refreshPolicy`, `SetuNotifications.content`, `connectionState`, `sessions`.

### AT-03 · Readiness engine
- **Files:** `core/readiness/.../SetupPathDetector.kt` (API level + `ConnectivityManager` transport → `WirelessDebugging` or `UsbTcpip`), `DeveloperOptionsCheck.kt` (`Settings.Global.DEVELOPMENT_SETTINGS_ENABLED`), `WirelessDebuggingCheck.kt` (best effort; confirm via SDK `Online.adbdEndpoint` and `warning`), `NotificationCheck.kt`, `RecheckOnResume.kt`.
- **Tests first:** P04 (branch selection for 10/Wi-Fi, 11/Wi-Fi, 15/cellular; policy can forbid the USB fallback).
- **SDK binding:** `ConnectionState.Online.adbdEndpoint`, `Online.warning` (`adbd_unreachable`).

### AT-04 · Battery and OEM readiness, MIUI install recovery
- **Files:** `core/readiness/.../BatteryCheck.kt` (`isIgnoringBatteryOptimizations`), `oem/OemIntents.kt` (resolve before launch, fall back to app details), `feature/setup/MiuiInstallSheet.kt`.
- **Tests first:** P04 OEM part, P06 denial path (hosting continues, in-app Stop visible).
- **SDK binding:** none (platform only).

### AT-05 · Guided setup UI
- **Files:** `feature/setup/SetupScreen.kt`, `SetupViewModel.kt`, `steps/*.kt` (Developer options, Wireless debugging, USB tcpip bootstrap with endpoint check, notifications, battery).
- **Tests first:** P04 end to end with fakes; the USB branch requires `Online.adbdEndpoint == 127.0.0.1:5555` before "unplug".
- **SDK binding:** `connectionState`, `Online.adbdEndpoint`.

### AT-06 · Solo hosting screen
- **Files:** `feature/host/HostScreen.kt`, `HostViewModel.kt`.
- **Tests first:** P03 (the code changes only when the agent emits a new `pairing_code`), P10 hosting part, `Reconnecting(retryInMs = -1)` renders without a countdown.
- **SDK binding:** `ConnectionState.Online(deviceId, pairingCode, adbdEndpoint, warning, path)`, `pair()`, `stop()`, `Reconnecting`, `GenAdbException.*`.

### AT-07 · Connected desktops and End session
- **Files:** `feature/host/SessionsList.kt`, `SessionRow.kt`.
- **Tests first:** P10 (rewritten: label shown as unverified, transport, path, End → `endSession(id)` true; unknown id → false, no crash), P14 phone half (row shows "reconnecting" on `DOWN`, removed on close), P22 phone half.
- **SDK binding:** `SetuManager.sessions: StateFlow<List<DeviceSession>>`, `DeviceSession(id, peerLabel, transport, kind, openedAtMs, path)`, `PathState`, `endSession(id)`.

### AT-08 · Debugger recovery and system pairing guidance
- **Files:** `feature/host/AdbdRecovery.kt`, `feature/setup/SystemPairingGuide.kt` (explains the Android dialog; the code is typed on the desktop, never into this app).
- **Tests first:** P10 `adbd_unreachable` part, P05 phone half (the app never asks for or stores the system code).
- **SDK binding:** `Online.warning`, `Online.adbdEndpoint`.

### AT-09 · Managed devices (EMM)
- **Files:** `feature/managed/ManagedScreens.kt`, `EnrollmentAckStore.kt` (stores a hash of `enroll_token`, so the transition shows once per enrollment).
- **Tests first:** P07 (transition once, waiting on `PolicyMissing("policy_json" | "enroll_token")`, `Blocked` → IT copy, no solo host or code in any managed state).
- **SDK binding:** `policyStatus`, `ConnectionState.PolicyMissing`, `ConnectionState.Blocked`, `pair()` → `PairingUnavailable` in corporate.

### AT-10 · Settings and device audit
- **Files:** `feature/settings/SettingsScreen.kt`, `feature/settings/DeviceAuditScreen.kt`, `res/xml/file_paths.xml` (FileProvider export).
- **Tests first:** P15 phone variant (shows `recentAuditEvents` read-only; exports `auditLogFile`; no in-app "Verified" claim, since verification happens with `setu audit verify`).
- **SDK binding:** `recentAuditEvents`, `auditLogFile`, `status()`.

---

## 7. Backend and SDK follow-ups (outside these repos)

- **Org token service** (required before DT-14 ships): takes an OIDC identity plus `identity.public_key` and returns an EdDSA Setu JWT with `cnf.key` binding and a short expiry; the refresher writes `--identity-file`.
- **EMM rollout guide:** push per-device policy from `GET /v1/policy?device=<id>`; `relay_pin` mandatory in corporate.
- **SDK v1.1.1 requests:** (1) `peer_user` (verified subject) and `peer_fingerprint` on `session_open` / `DeviceSession`; (2) `transport` on `session_up` or a `stream_open` event; (3) `expires_at` on `SessionInfo` / `session_up` when a cap applies; (4) solo `trustedDesktops()` / `revokeDesktop()` on the phone; (5) a daemon `shutdown` RPC (or exit when the last authenticated client asks), so Quit can stop a daemon the app attached to rather than spawned; (6) `session.stop` should tell the phone. `SetuSession.Stop` cancels the context and `RunDesktop` runs `closeAll("")`, which closes each tunnel without a close record, so the phone waits out the 90 s rejoin window showing "Path: reconnecting" (read in `core/internal/engine/{connect,tunnel}.go` and seen on a POCO F1, 2026-12-23). Item 2 is also why the desktop shows "Path unknown" in Solo while the phone already shows `relay-tcp`: `session_up` carries only `addr` and `device_id`.
- **Device lab gate** before enabling DT-10 by default: Pixel (Android 15, Wi-Fi), Samsung (Android 14), Xiaomi (Android 10 tcpip, cellular), and one ColorOS phone. Cover pairing, a 60 s airplane-mode outage, `endSession`, and session cap expiry.
