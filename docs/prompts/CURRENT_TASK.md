# Builder prompt · UK-07 · Flaky corporate tests and DT-15/DT-16 nits

You are the builder for one ticket in `SumukhaK/Setu-Desktop`. Do this ticket only, open one PR, then stop.

## 0. Read first (in this order, nothing else)

1. `docs/TDD_TICKETS.md` §5a "UK-07" (the flake history and both nit lists).
2. `docs/CODEBASE_MEMORY.md` AD-6, AD-7 (supervisor, attach record) and AD-10.
3. `src-tauri/src/daemon/supervisor.rs`: `start_once` (attach path), the run loop that publishes `DaemonState::Ready` and then calls `supervise`, and `supervise` itself.
4. `src-tauri/tests/support/fake_daemon.rs`: `serve` accepts **one** connection only.
5. `src-tauri/tests/corporate_commands.rs`: `free_port()`, `stopping_after_an_attached_switch_leaves_the_daemon_reachable`, and the two sign-in tests that call `profile(&idp, free_port())`.
6. `src-tauri/src/commands/corporate.rs::sign_in` (binds `profile.redirect_port`).
7. For the nits: `src/app/DevicesPage.tsx`, `src/state/presenceStore.test.ts`, `src-tauri/src/commands/devices.rs` (`device_presence_with_timeout`), `src/features/session/EndedNotice.tsx`, `src/features/pair/pairPort.ts` (`outcomeMessage`), `src-tauri/src/app/mod.rs` (where `CorporateStatus.label` is set).

**Facts this ticket relies on (from the architect's DT-15 and DT-16 reviews, 2026-12-12, against `develop`):**

- **Flake A.** `stopping_after_an_attached_switch_leaves_the_daemon_reachable` fails about 1 in 15 runs locally, and only when the file's tests run in parallel. It has never failed alone.
  - Instrumented run: the FakeDaemon received the attach `auth` and replied, then the attached connection ended at once. The supervisor restarted, and the next attach hit the spent one-connection FakeDaemon (connection refused). The test's `states.wait_for(Ready { attached: true })` then timed out.
  - Two leads, neither proven:
    - **(a)** `tokio::sync::watch` keeps only the latest value. If the attached connection dies quickly, `Ready` can be overwritten by `Starting` before the test task polls, so `wait_for` can miss a `Ready` that really happened.
    - **(b)** Something ends the attached connection right after `auth`: the FakeDaemon `serve` loop, the client's reader task, or a `supervise` branch that treats an empty notification stream as death. Under parallel load, look for a timeout or a dropped handle.
- **Flake B.** gates-windows once saw a sign-in test return something other than `invalid_token`. `free_port()` binds a port, drops it, and then `sign_in` binds it again, so another test can take it in between. UK-06 changed `free_port()` to hand out ports from a per-process range (20000 + pid % 1000 × 10, wrapping over 2000). That did not measurably lower the rate.
- **DT-15 nits:**
  - `DevicesPage` computes the corporate condition twice.
  - The `presenceStore` "four fields" test cannot fail.
  - `device_presence_with_timeout` is `pub` only for tests.
- **DT-16 nits:**
  - A failed Reconnect renders its `RecoveryPanel` as a second `role="alert"` next to the ended notice instead of inside it.
  - Solo `outcomeMessage` has copy for corporate-only outcomes, which can never occur in Solo.
  - `CorporateStatus.label` is set only at startup.

## 1. Goal

`tests/corporate_commands.rs` passes reliably in parallel, with each flake root-caused and fixed in the code that is actually wrong, whether that is production or test support. The six review nits are cleaned up with no behaviour change visible to users, except the single alert in the ended notice.

Out of scope:

- New features.
- Any change to the SDK contract.
- Rewriting `FakeDaemon` beyond what the root cause needs.
- Release work (develop → main).

## 2. Files (change only these, and only as needed)

```
src-tauri/src/daemon/supervisor.rs           only if the root cause is here
src-tauri/tests/support/fake_daemon.rs       only if the root cause is here
src-tauri/tests/corporate_commands.rs        flake B fix; flake A fix only if the test itself is wrong
src-tauri/src/commands/corporate.rs          only if flake B's fix needs sign_in to accept a pre-bound listener (see §3.2)
src-tauri/src/commands/devices.rs            device_presence_with_timeout visibility
src-tauri/tests/device_commands.rs           follow the visibility change
src/app/DevicesPage.tsx                      compute the corporate condition once
src/state/presenceStore.test.ts              make the "four fields" test able to fail
src/features/session/EndedNotice.tsx         RecoveryPanel inside the notice
src/features/session/EndedNotice.test.tsx    one alert
src/features/corporate/RecoveryPanel.tsx     only if it needs an `asAlert`/role prop for nesting
```

## 3. Decisions (fixed by the architect; do not reinterpret)

1. **Flake A: root cause first.**
   - Reproduce it with a stress loop and record the baseline failure count in the PR:
     - Linux/macOS: `for i in $(seq 1 40); do cargo test -q --test corporate_commands -- --test-threads=16 || echo FAIL $i; done`
     - Windows: the PowerShell equivalent.
   - Then add temporary tracing (removed before the PR) and find which of lead (a) or (b), or something else, is true.
   - The fix must be in the component that is wrong:
     - **If (a)** — `Ready` really was published and the test missed it — the test must observe the state history: for example, collect states from `subscribe()` in a task into a `Vec`. Do not add sleeps, and do not loosen the assertion. Production code is not changed.
     - **If (b)** — the connection really ends — fix whatever ends it. If that is production code (`supervise` or the RPC client), add a unit or integration test that reproduces it deterministically.
   - After the fix, the same loop must show **0 failures in 40 runs**. Paste both counts.
2. **Flake B: remove the race; don't just lower its odds.**
   - The preferred fix is a test-only change. The test binds `127.0.0.1:0`, keeps the listener, and hands it to `sign_in`. That needs a small seam: `SignInRequest` takes an optional pre-bound `std::net::TcpListener` used instead of binding `redirect_port`. Production passes `None`, and the redirect URI still uses the profile's port.
   - If that seam turns out more invasive than ~20 lines, stop and explain in the PR instead.
   - `free_port()` is then deleted.
3. **Never** add `#[ignore]`, retries, longer timeouts as a fix, `--test-threads=1` in CI, or a `serial` crate.
4. **Nits:**
   - `DevicesPage` computes `corporate` once and reuses it.
   - The "four fields" test must fail if a fifth field (for example `transport`) leaks through. Assert the exact key set of each row.
   - `device_presence_with_timeout` becomes `pub(crate)` with a `#[cfg(test)]` unit test in `devices.rs`, or tests call `device_presence` with a short injected timeout. Pick whichever needs no `#[allow]`.
   - `EndedNotice` renders the reconnect `RecoveryPanel` **inside** its own `role="alert"` container, with no nested alert role. The test asserts exactly one `alert` and that the SSO button is still there.
   - Leave the Solo copy for corporate-only outcomes as it is. It is harmless, and deleting it would break type exhaustiveness. Leave the startup-only `label` as well; a later Settings ticket owns it. Record both as "won't fix" in the PR.

## 4. TDD: write these tests first, see them fail, then implement

- **Flake A:** the stress-loop baseline is the red evidence. For lead (b), also add a deterministic reproduction test that fails before the fix.
- **Flake B:** the sign-in tests use the pre-bound listener. A test asserts that the redirect URI still carries the profile's port when a listener is passed.
- **Nits:** the stricter presence test (red if you add a `transport` key to the fake row), and the `EndedNotice` single-alert test (red against today's sibling alert).

## 5. Gates (all must pass before you push)

From the repo root:

```
npm ci
npm run typecheck && npm run lint && npm run format:check && npm test && npm run test:scripts && npm run build
```

From `src-tauri/`:

```
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

Also run the §3.1 stress loop: 40 runs, 0 failures, on your machine. All three CI jobs must be green on the PR head **without a re-run**.

Don't use any of these: `#[allow(...)]`, `unwrap()` outside tests, `eslint-disable`, `@ts-ignore` / `@ts-expect-error`, `any`, non-null `!`, inline styles, sleeps as synchronisation.

## 6. Karpathy pillars (enforced at review)

1. **Think before coding.** The PR opens with `## Root causes`, one paragraph per flake: what actually happened, how you proved it, and why the fix addresses that cause and not the symptom. Then `## Assumptions & Trade-offs`.
2. **Simplicity first.** The smallest change at the real cause. No new test framework or crates.
3. **Surgical changes.** Touch only §2. Branch from the latest **`develop`** as `upkeep/UK-07-flaky-corporate-tests`, with atomic commits:
   - `test(desktop): …` red
   - `fix(desktop): …` green
   - `refactor(desktop): …` for the nits
4. **Goal-driven TDD.** Paste the stress-loop counts before and after, the red excerpts, the green gate output and the CI links.

## 7. PR and hard stop

Open one PR **against `develop`** titled `fix(desktop): UK-07 flaky corporate tests and review nits`, with this body:

```
Ticket: UK-07 (docs/TDD_TICKETS.md §5a)

## Root causes
- Flake A: …
- Flake B: …

## Assumptions & Trade-offs
- …

## What changed
- one line per file

## Test evidence
- stress loop before/after (OS, counts), red, green, CI links, won't-fix nits with reasons

## Out of scope (left for later tickets)
- corporate label refresh after Settings changes, release develop → main
```

Then stop immediately. Don't start another ticket, don't edit `docs/`, and don't merge.
