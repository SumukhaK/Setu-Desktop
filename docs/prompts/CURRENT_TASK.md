# Builder prompt · BF-01 · Lost banner stays after ADB reattaches

You are the builder for one ticket in `SumukhaK/Setu-Desktop`. Do this ticket only, open one PR, then stop.

## 0. Read first (in this order, nothing else)

1. `docs/CODEBASE_MEMORY.md` (AD-9, AD-10, AD-13).
2. `docs/TDD_TICKETS.md` §5b "BF-01" and §3 P14.
3. GitHub issue [#55](https://github.com/SumukhaK/Setu-Desktop/issues/55).
4. Setu-SDK v1.1.0 `API_SPEC.md` §1.5, the "Path events" paragraph: https://github.com/SumukhaK/Setu/blob/v1.1.0/API_SPEC.md
5. The code you'll change: `src/features/session/{rejoinMachine.ts,RejoinBanner.tsx}` and their tests. Read `src/features/adb/adbStatus.ts` (`attachmentOf`) and `src/state/sessionStore.ts` (how `path_*` events update `tunnels`).

**Facts this ticket relies on (traced by the architect on 2026-12-13 against `develop`):**

- An outage longer than the 90 s rejoin window ends tunnel T1 with `path_lost`, and the SDK closes that adb connection. `sessionStore` then records `tunnels[T1] = { state: "lost", at }` and ignores every later event for T1.
- The reattach is the user's **Connect ADB**: `adb connect` to the same session address. It opens a **new tunnel** T2. The SDK sends path events only for an outage on an existing tunnel ("at most one `path_down` per outage, followed by exactly one `path_up` or `path_lost`"), so T2 sends none.
- Solo has audit off (DT-13), so no `audit_session_start` arrives for T2 either. The desktop has no event that names T2.
- `rejoinViewOf` returns `lost` while the newest lost tunnel is newer than the newest `up` tunnel. With no `path_up` ever arriving, the banner never clears. That is issue #55.
- The only signal the desktop does get is local ADB: the session's `adbAddr` row turns `device` again (`attachmentOf(...) === "attached"`). AD-13 makes that an exact serial match, observed in Rust and never trusted from the UI.

## 1. Goal

The lost banner goes away when local ADB reattaches to that session after the loss, and it stays when nothing has reattached. Every other rejoin behaviour is unchanged: holding at 10 s, a `path_up` clearing it, Dismiss, and the "still attached" suffix.

Out of scope:

- An automatic `adb connect` after a loss.
- Any change to `sessionStore` or the Rust core.
- An SDK "tunnel opened" event. That would be an SDK ask; note it in the PR.

## 2. Files (change only these)

```
src/features/session/rejoinMachine.ts        rejoinViewOf takes the time ADB was last seen becoming attached
src/features/session/rejoinMachine.test.ts   new cases
src/features/session/RejoinBanner.tsx        records when attachment turns "attached" and passes it in
src/features/session/RejoinBanner.test.tsx   new cases
```

## 3. Decisions (fixed by the architect; do not reinterpret)

1. **The rule stays pure.** The signature becomes `rejoinViewOf(session, now, dismissed, attachedSince: number | null)`. A lost tunnel is **superseded** when `attachedSince !== null && attachedSince > lost.at`. Superseded lost tunnels never produce the `lost` view.
2. **It needs a transition.** `attachedSince` is the clock time at which `RejoinBanner` saw the session's attachment change **to** `"attached"` from anything else. It goes back to `null` whenever the attachment is not `"attached"`.
   - A `device` row that was already present before the loss gives an `attachedSince` that is older than `lost.at`, so it does not hide a fresh loss. adb can briefly keep a stale row after the tunnel dies.
   - On first render, an attachment that is already `"attached"` counts as seen at mount time. The banner can't know more, and the session is attached now.
3. **No setState inside an effect, and no ref read during render.** Store the previous attachment alongside `attachedSince` in one `useState` and update both during render when the attachment changes (React's "adjusting state when a prop changes" pattern). `eslint-plugin-react-hooks` v7 must stay clean.
4. Only the lost view changes. Holding, the "Local ADB is still attached." suffix, a `path_up` clearing it, Dismiss and `nextWakeAt` stay as they are.
5. **Copy is unchanged.** No new message appears when the banner clears.

## 4. TDD: write these tests first, see them fail, then implement

- **`rejoinMachine.test.ts`:**
  - lost at 1000 with `attachedSince` 2000 → `none`;
  - lost at 1000 with `attachedSince` 500 → `lost`;
  - lost at 1000 with `attachedSince` null → `lost`;
  - a superseded lost tunnel plus another down tunnel past 10 s → `holding`;
  - every existing case passes unchanged, with `null` added as the fourth argument.
- **`RejoinBanner.test.tsx`** (fake clock, re-render with new props):
  - **Issue #55:** lost with ADB `absent`, then advance the clock, then re-render with ADB `device` → no alert.
  - lost while ADB was already `device` and never dropped → the alert stays.
  - lost with ADB `device`, then `offline`, then `device` again later → no alert.
  - lost, then a `path_up` on another tunnel → no alert (regression).
  - Dismiss and the holding/suffix tests are unchanged.

## 5. Gates (all must pass before you push)

From the repo root:

```
npm ci
npm run typecheck && npm run lint && npm run format:check && npm test && npm run test:scripts && npm run build
```

From `src-tauri/` (nothing changes there, but CI runs it):

```
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

All three CI jobs must be green on the PR head. `tests/corporate_commands.rs` has a known intermittent failure (UK-07). If it fails, re-run once and say so in the PR, but never weaken or skip it.

Don't use any of these: `eslint-disable`, `@ts-ignore` / `@ts-expect-error`, `any`, non-null `!`, inline styles.

**Manual check** (optional; name the OS and phone, or say why it was skipped):
1. Pair the phone and press **Connect ADB**.
2. Stop hosting on the phone for more than 2 minutes, then start it again.
3. Press **Connect ADB**.
4. Screenshot the session card without the lost banner.

## 6. Karpathy pillars (enforced at review)

1. **Think before coding.** The PR opens with `## Assumptions & Trade-offs`: why ADB attachment is the clearing signal (no event names the new tunnel), why a transition is required, and the mount-time edge case.
2. **Simplicity first.** One new argument and one piece of state. No new hook file, context or store field.
3. **Surgical changes.** Touch only §2. Branch from the latest **`develop`** as `bugfix/BF-01-lost-banner-reattach`, with atomic commits:
   - `test(desktop): …` red
   - `fix(desktop): …` green
4. **Goal-driven TDD.** Commit the failing tests first. Paste the red excerpt, green gate output and CI links into the PR. List every existing test you changed (only the added argument is expected).

## 7. PR and hard stop

Open one PR **against `develop`** titled `fix(desktop): BF-01 clear the lost banner after ADB reattaches`, with this body:

```
Fixes #55

Ticket: BF-01 (docs/TDD_TICKETS.md §5b) · JOURNEYS P14

## Assumptions & Trade-offs
- …

## What changed
- one line per file

## Test evidence
- red, green, CI links, counts, manual check (OS, phone, screenshot) or why it was skipped, changed existing tests

## Out of scope (left for later tickets)
- auto adb connect after a loss, an SDK tunnel-opened event, BF-02, UK-07
```

Then stop immediately. Don't start BF-02, don't edit `docs/`, and don't merge.
