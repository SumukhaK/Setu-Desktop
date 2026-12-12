# Builder prompt · DT-15 · Corporate device directory

You are the builder for one ticket in `SumukhaK/Setu-Desktop`. Do this ticket only, open one PR, then stop.

## 0. Read first (in this order, nothing else)

1. `docs/CODEBASE_MEMORY.md` (AD-1 to AD-15, especially AD-5, AD-9, AD-11 and AD-14).
2. `docs/TDD_TICKETS.md` §5 "DT-15", §3 P08/P09/P21.
3. `docs/JOURNEYS.md` J3 step 1 (the Corporate presence rules), the Daemon lifecycle `events.dropped` bullet, and P08/P09/P21.
4. `docs/SCREENS.md` D03 and "Prototype RPC boundary".
5. Setu-SDK v1.1.0 `API_SPEC.md` §2.1 (`devices.presence`), §2.2 (`events.dropped`), §5.2 (presence for users): https://github.com/SumukhaK/Setu/blob/v1.1.0/API_SPEC.md
6. The v1.1.0 source the facts below came from: `core/internal/daemon/daemon.go` (`devices.presence`, error table), `core/pkg/genadb/presence.go`, `core/internal/engine/relay.go` (`presence()`), `core/internal/engine/corporate.go` (`devicesFor`).
7. The code you'll use or change: `src-tauri/src/commands/{devices.rs,mod.rs}`, `src-tauri/src/app/mod.rs`, `src-tauri/tests/{device_commands.rs,e2e_real_daemon.rs,support}`, `src/{App.tsx,main.tsx}`, `src/app/{DevicesPage,WorkspacePage}.tsx`, `src/features/devices/*`, `src/state/{clock,useSessions,sessionStore}.ts`, `src/platform/tauri.ts`, `src/styles/app.css`.

**Facts this ticket relies on (verified by the architect on 2026-12-12 against `develop` and a live SDK v1.1.0 corporate relay + daemon):**

- `devices.presence` takes no params and returns `{devices:[{device_id, online, connected_at?, transport?, sessions}]}`. The daemon does not decode params for it (extra keys are ignored), but send **no params** (`call("devices.presence", None)`).
- The list is **every device the policy grants the signed-in user, sorted by id, offline ones included**. An offline device is `{device_id, online:false, sessions:0}` with no `connected_at`/`transport`. A user with no grants gets `{devices:[]}`.
- Online: `{device_id:"dev-A", online:true, connected_at:"2026-12-12T05:42:11.475115573Z", transport:"tcp", sessions:0}`. `transport` is how the **phone reaches the relay** (`tcp|ws|wss`), not the session path (P09). `sessions` counts relayed sessions to that device from **any** user.
- A device that disconnects shows `online:false` on the next call (seen within 1.5 s). A device revoked by the admin is reported `online:false` (never available); revocation is not revealed.
- Errors seen live: corporate daemon **without a token** → `-32010` denied (`"presence needs corporate mode and an identity token"`); **Solo** daemon → `-32010`; **relay unreachable** → `-32603` internal (`"dial tcp …: connection refused"`), **not** `-32011`. From the source: revoked user → `-32014`; token invalid/expired → `-32015`/`-32016`.
- There is **no presence event**. Presence is poll-only.
- The corporate supervisor's `NicknameStore` already uses the active workspace's state dir (DT-14), so `device_set_nickname` works for corporate ids unchanged. `session_connect_device` already works for a granted id.
- `DeviceDetail` only reads `device.device_id` and `device.nickname`.
- The event hub bumps its epoch on every resync (`events.dropped`, a new connection, `session_resync` from tray restore). The UI already holds that number as `useSessions(...).epoch`.
- A corporate `setu relay` exits at start unless its `--state` dir already exists (it creates `relay-audit.jsonl` and `audit-anchor.key` there). `setu keygen --state D` prints one JSON line `{"event":"pubkey","pubkey":"<43-char base64url>"}`.
- CI `e2e-linux` already builds `setu`, `setu-daemon` and `genadb-testidp`; no workflow change is needed.

## 1. Goal

In a corporate workspace, the **Devices** page lists the user's granted devices from `devices.presence` with honest availability: **Online** or **Offline** only from a successful snapshot received less than 60 s ago, otherwise **Last seen unknown**. The user can set a local nickname and connect to a device by id. Solo is unchanged.

Out of scope:

- Corporate recovery copy for `-32014..-32018`, `-32025`, `-32026` and P22 (DT-16). Connect errors keep today's `connectMessage` mapping.
- Showing `transport`, `connected_at` or a "last seen" time. Forget in corporate (grants are managed by the org).
- Any presence push, background polling while the Devices page is closed, or Solo presence.

## 2. Files (change only these)

```
src-tauri/src/commands/devices.rs          PresenceRow, PresenceOutcome, device_presence()
src-tauri/src/commands/mod.rs              re-export the new items
src-tauri/src/app/mod.rs                   #[tauri::command] devices_presence + register it
src-tauri/tests/device_commands.rs         presence tests (FakeDaemon)
src-tauri/tests/e2e_real_daemon.rs         real corporate relay presence test
src/features/devices/presencePort.ts       type-only PresencePort + outcome mirror + messages
src/state/presenceStore.ts                 pure snapshot reducer + freshness view
src/state/usePresence.ts                   poll / focus / epoch hook
src/features/devices/CorporateDirectory.tsx  the corporate list
src/features/devices/DeviceDetail.tsx      narrow the device prop; optional canForget
src/app/DevicesPage.tsx                    Solo list or corporate directory
src/app/WorkspacePage.tsx                  replace the "arrives in DT-15" line
src/App.tsx                                Devices in corporate; pass presencePort + epoch
src/main.tsx                               pass tauriPresencePort
src/platform/tauri.ts                      tauriPresencePort
src/state/presenceStore.test.ts            new
src/state/usePresence.test.tsx             new
src/features/devices/CorporateDirectory.test.tsx  new
src/App.test.tsx                           corporate Devices rail + copy change
src/styles/app.css                         only if a presence tone needs a rule
```

Don't touch anything else: no `docs/`, no Tauri capabilities, no `tauri.conf.json`, no npm or Cargo dependency, no CI. Say in the PR if any other file is unavoidable.

## 3. Decisions (fixed by the architect; do not reinterpret)

### 3.1 Native command

- `commands/devices.rs`: `pub async fn device_presence(client: Option<RpcClient>, store: &NicknameStore) -> PresenceOutcome`.
- `PresenceRow { device_id: String, online: bool, sessions: u32, nickname: Option<String> }` (Serialize). **Drop `transport` and `connected_at` at the bridge**: P09 forbids the first as a path and P08 forbids the second as a clock, and nothing in D03 needs them. Join nicknames by exact id (AD-14), keep the daemon's order, skip rows whose id fails `valid_device_id`. Clamp a negative or huge `sessions` by deserializing as `u32` (a row that fails to decode makes the whole result malformed).
- `PresenceOutcome` (serde tag `outcome`, snake_case): `listed { devices }`, `not_ready` (no Ready client), `sign_in_needed` (`-32010`, `-32015`, `-32016`), `revoked` (`-32014`), `timed_out` (10 s, `tokio::time::timeout` around the call), `failed { code: Option<i64> }` (everything else, including `-32603` relay unreachable and a malformed result → `code: None`). No error text crosses.
- `app/mod.rs`: `devices_presence(state) -> Result<PresenceOutcome, String>` using `ready_client(&state)` and `state.nicknames`, registered in `generate_handler!`. It runs in Solo too and maps to `sign_in_needed` there; the UI never calls it in Solo.

### 3.2 UI port and store

- `presencePort.ts` (type-only, AD-9): `PresenceRow`, `PresenceOutcome` mirrors, `interface PresencePort { presence(): Promise<PresenceOutcome> }`, and `presenceMessage(outcome)`: `not_ready` → "The Setu service isn't ready yet. Try again in a moment."; `sign_in_needed` → "Sign in with your organization to see your devices."; `revoked` → "Your access was revoked. Contact your administrator."; `timed_out` / `failed` → "Couldn't reach your organization's relay. Availability is unknown." (append ` (error N)` when `code` is a number). `listed` → `null`.
- `presenceStore.ts`, pure: state `{ rows: PresenceRow[], receivedAt: number | null, lastFailed: boolean, message: string | null }`.
  - `listed` at `now` → `rows` replaced, `receivedAt = now`, `lastFailed = false`, `message = null`.
  - any other outcome (or a rejected invoke, which the hook maps to `failed { code: null }`) → keep `rows`, `lastFailed = true`, `message = presenceMessage(...)`. `receivedAt` is left alone.
  - `availabilityOf(state, row, now)`: `"unknown"` when `receivedAt === null`, `lastFailed`, or `now - receivedAt >= 60_000`; else `row.online ? "online" : "offline"`. The clock is the injected `Clock` (monotonic `performance.now()`); `connected_at` is never read anywhere.
- `usePresence(port, clock, epoch, enabled)`:
  - When `enabled`: fetch once on mount, then every **30 s**, on `window` `focus`, and whenever `epoch` increases (that is the P21 resync: the hub bumps the epoch after `events.dropped`, a reconnect or a tray restore). Presence has no events, so "before applying further events" needs no ordering; the next snapshot is enough.
  - A request counter drops a response that is older than one already applied.
  - Re-render at `receivedAt + 60_000` (one timer) so a stale snapshot flips to **Last seen unknown** without waiting for the next poll.
  - Clear every timer and the focus listener on unmount or when `enabled` turns false; no update after unmount.
  - Not enabled (Solo, or the Devices page not shown) → no calls at all.

### 3.3 Directory UI

- `DevicesPage` takes `mode`. Solo: unchanged `DeviceList`. Corporate: heading **Devices**, subtitle **"Devices your organization lets you use"**, then `CorporateDirectory`.
- `CorporateDirectory({ presencePort, devicesPort, clock, epoch, liveDeviceIds })`: a `.card.device-card` with `<h2>` **Organization devices**, the store message as a `role="alert"` `.notice` with a **Refresh** button (calls the same fetch), the empty copy **"Your organization hasn't granted you any devices."** when the last snapshot listed none, and a `.list` of `.list-row` buttons reading `"<nickname> · <device_id> · <Online|Offline|Last seen unknown>"` (no nickname → `"<device_id> · …"`), plus **"· N sessions open"** only when online, fresh and `sessions > 0` (`1 session open` for one).
- Selecting a row opens `DeviceDetail` with `canForget={false}`. Narrow `DeviceDetail`'s `device` prop to `Pick<DeviceRow, "device_id" | "nickname">` and add `canForget?: boolean` (default `true`); when false, the Forget button and its confirm are not rendered. Solo behaviour and its tests stay as they are. After a nickname save or a connect, refetch presence.
- Connect stays enabled whatever the availability (a stale "Offline" must not block a real connect); the daemon's answer decides.
- `App.tsx`: add `"devices"` to the rail in corporate too when both `devicesPort` and `presencePort` are present; pass `mode`, `presencePort`, `clock` and `sessions.epoch`. `usePresence` is enabled only while the corporate Devices page is mounted.
- `WorkspacePage`: replace "Device access is managed by your organization. The directory arrives in DT-15." with **"Device access is managed by your organization. Open Devices to connect."** Keep **Pair new device** hidden in corporate.
- Tones, if you show a status chip: Online `.status.good`, Last seen unknown `.status.warning`, Offline plain text. No inline styles; the production CSP must stay happy.

### 3.4 Boundaries

- AD-1: `commands/` never imports Tauri; the wrapper lives in `app/mod.rs`.
- AD-5/AD-11: presence carries no secret, but no daemon error text or `transport`/`connected_at` crosses the bridge.
- AD-9: only `platform/tauri.ts` imports `@tauri-apps/api`; components take `PresencePort`.
- AD-14: nicknames are keyed by the exact id and never sent to the daemon.

## 4. TDD: write these tests first, see them fail, then implement

- **`tests/device_commands.rs`** (FakeDaemon):
  - P08 listed: `devices.presence` called once with **no `params`**; rows keep daemon order, join nicknames by exact id, and the serialized outcome JSON contains no `transport` and no `connected_at`.
  - Empty list → `listed { devices: [] }`; a row with an invalid id is skipped; a malformed result (missing `devices`, `online` not a bool, negative `sessions`) → `failed { code: None }`.
  - `-32010`, `-32015`, `-32016` → `sign_in_needed`; `-32014` → `revoked`; `-32603` and `-32011` → `failed { code }`; no client → `not_ready`; a reply delayed past the timeout → `timed_out` (use a short test timeout through a `pub(crate)`/test seam or `tokio::time::pause`, not a real 10 s wait).
  - A nickname change leaves the id and the presence row unchanged (P08 last sentence).
- **`tests/e2e_real_daemon.rs`** (skips unless `SETU_E2E_BIN_DIR` has `setu`, `setu-daemon`, `genadb-testidp`):
  - `genadb-testidp init --dir <idp> --relay-id e2e-relay --grant alice:dev-A,dev-B --grant bob:`.
  - `mkdir <relay-state>`, then `setu relay --mode corporate --policy <idp>/policy.json --listen 127.0.0.1:<free port> --state <relay-state>`.
  - Corporate `setu-daemon --mode corporate --identity-file <empty file> --policy <idp>/policy.json --relay 127.0.0.1:<port>`; `devices.presence` before any token → `-32010`.
  - Issue a user token for `alice` bound to `identity.public_key`, `auth.set_token`, then `device_presence` → `listed` `[dev-A offline 0, dev-B offline 0]`.
  - Bring `dev-A` online: `setu keygen --state <devA>` → pubkey; `genadb-testidp issue --dir <idp> --sub dev-A --typ device --key <pubkey>`; `setu device --mode corporate --relay 127.0.0.1:<port> --enroll <jwt> --policy <idp>/policy.json --state <devA> --adbd 127.0.0.1:9`. Poll until `dev-A` is `online:true` (≤ 10 s), `dev-B` still offline.
  - Kill the device agent; poll until `dev-A` is offline again (≤ 10 s).
- **`src/state/presenceStore.test.ts`**: fresh at 59 999 ms, unknown at exactly 60 000; never fetched → unknown; a failure after a success keeps the rows and makes every row unknown; a later success clears it; revoked device (`online:false`) shows offline; `connected_at` is not even in the type.
- **`src/state/usePresence.test.tsx`** (fake timers, fake port): one call on mount; a call at 30 s; a call on `window` focus; a call when `epoch` goes 3 → 4 and none when it stays; stale responses dropped (resolve the first after the second); a rejected promise maps to the failed message; the 60 s re-render flips to unknown with no new poll; nothing runs after unmount or with `enabled=false`.
- **`src/features/devices/CorporateDirectory.test.tsx`**: row copy for online/offline/unknown and the sessions suffix; empty-grant copy; each message and Refresh; selecting a row shows nickname + Connect and **no Forget**; connect calls `devicesPort.connect(exact id)`; `document.body.textContent` never contains `tcp`, `wss` or the fixture `connected_at`.
- **`src/App.test.tsx`**: corporate shows **Devices** in the rail and opens the directory (no Settings still); Solo Devices page unchanged; the Workspace copy change.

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

Don't use any of these: `#[allow(...)]`, `unwrap()` outside tests, `eslint-disable`, `@ts-ignore` / `@ts-expect-error`, `any`, non-null `!`, inline styles. If a gate fails for a reason you can't fix in code, stop and report the exact error.

**Manual check** (name the OS; optional if you have no corporate setup, then say so): run the app against the e2e-style corporate relay with `SETU_CORP_PROFILE`, sign in, open **Devices**, and screenshot: both granted devices **Offline**; `dev-A` **Online** after its agent starts; **Last seen unknown** about a minute after stopping the relay.

## 6. Karpathy pillars (enforced at review)

1. **Think before coding.** The PR opens with `## Assumptions & Trade-offs`: why `transport`/`connected_at` are dropped at the bridge, why a failed poll makes every row unknown, why polling runs only while the page is open, and that `sessions` counts all users' sessions.
2. **Simplicity first.** One command, one pure store, one hook, one component. Keep new files under ~200 lines. No new dependency, no context provider, no global poller.
3. **Surgical changes.** Touch only §2. Branch from latest **`develop`** as `feature/DT-15-corporate-directory`, with atomic commits:
   - `test(desktop): …` red (Rust, e2e, UI)
   - `feat(desktop): …` green
4. **Goal-driven TDD.** Commit the failing tests first. Paste the red excerpt, green gate output and CI links into the PR. List every existing test you had to change and why (only the copy change and the `DeviceDetail` prop type should need it).

## 7. PR and hard stop

Open one PR **against `develop`** titled `feat(desktop): DT-15 corporate device directory`, with this body:

```
Ticket: DT-15 (docs/TDD_TICKETS.md §5) · JOURNEYS P08, P09, P21 · SCREENS D03

## Assumptions & Trade-offs
- …

## What changed
- one line per file

## Test evidence
- red, green, CI links, counts, manual check (OS, screenshots) or why it was skipped, changed existing tests

## Out of scope (left for later tickets)
- DT-16 corporate recovery copy and P22; showing transport or a last-seen time; corporate forget
```

Then stop immediately. Don't start DT-16, don't edit `docs/`, and don't merge.
