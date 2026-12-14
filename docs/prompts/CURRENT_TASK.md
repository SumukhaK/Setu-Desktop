# Builder prompt · BF-02 · Windows GNU dev build setup and check

You are the builder for one ticket in `SumukhaK/Setu-Desktop`. Do this ticket only, open one PR, then stop.

## 0. Read first (in this order, nothing else)

1. `docs/TDD_TICKETS.md` §5b "BF-02" (including its "Prompt decision" line).
2. GitHub issue [#53](https://github.com/SumukhaK/Setu-Desktop/issues/53) (the linker output, root cause and workaround).
3. `README.md` (the intro, "Build the native core", "Build an installer").
4. `scripts/sidecar/build-daemon.mjs` and `sidecar.test.mjs`: copy their style (`execFile` with argument arrays, injectable dependencies, `node:test`).
5. `src-tauri/build.rs` (it already copies `WebView2Loader.dll` for the GNU target) and `package.json`.

**Facts this ticket relies on (checked by the architect on 2026-12-14 against `develop`):**

- On the GNU Rust toolchain (`host: x86_64-pc-windows-gnu`), `npm run tauri dev` fails at the final link unless a full MinGW-w64 (WinLibs) `mingw64\bin` is on `PATH`. rustup's self-contained `ld.exe` resolves first and ships no MinGW runtime libraries. `gates-windows` uses MSVC, so CI never sees this.
- `gcc -print-file-name=libmingwex.a` prints an **absolute path** when gcc can find the library. It prints the **bare name** `libmingwex.a` when it can't. So the check is: the output is absolute **and** that file exists.
- The local Tauri CLI is `node_modules/@tauri-apps/cli/tauri.js`. Running it as `process.execPath tauri.js dev` needs no shell and no `npm.cmd`.
- The GNU link prints a non-fatal `.rsrc merge failure: multiple non-default manifests` warning even when it succeeds.
- `npm run test:scripts` (`node --test "scripts/**/*.test.mjs"`) already runs in both gates jobs (DT-17). New `*.test.mjs` files under `scripts/` are picked up with no CI change.
- `README.md` still opens with "Browser wireframes for the Setu desktop companion…", and "Build the native core" still says "It's a plain library for now; the Tauri app shell and the React UI arrive in later tickets." Both are out of date.

## 1. Goal

A developer on a Windows GNU toolchain without MinGW gets one clear remediation message and exit code 1, not a linker dump. With MinGW set up, either on `PATH` or through `SETU_MINGW_BIN`, the same command starts the app. MSVC, Linux and macOS developers see no difference. The README documents both Windows setups.

Out of scope:

- A Windows GNU CI job.
- Moving CI off MSVC.
- Any Rust, `build.rs` or UI change.
- A PowerShell script. Node replaces it; the ticket records why.

## 2. Files (change only these)

```
scripts/dev/preflight.mjs        pure: host triple + probe results → { ok: true } | { ok: false, remediation }
scripts/dev/dev.mjs              CLI: rustc -vV, SETU_MINGW_BIN prepend, gcc probes, preflight, then launch tauri dev
scripts/dev/preflight.test.mjs   node:test: preflight rules + PATH prepend + injected launcher
package.json                     "dev:desktop": "node scripts/dev/dev.mjs"
README.md                        intro fix, "Build the native core" fix, new "Windows development" section
```

## 3. Decisions (fixed by the architect; do not reinterpret)

1. **`preflight.mjs` is pure.**
   - It exports `isWindowsGnu(triple)` (true for `*-pc-windows-gnu` and `*-pc-windows-gnullvm`) and `preflight({ hostTriple, gccPath, mingwexPath, fileExists })`.
   - It returns `{ ok: true }` for every non-GNU host **without** looking at the probes.
   - On a GNU host it returns `{ ok: true }` only when `gccPath` is non-null, `mingwexPath` is absolute (`path.win32.isAbsolute`), and `fileExists(mingwexPath)` is true. Otherwise it returns `{ ok: false, remediation }`.
2. **`withMingwBin(env, platform)`** (also in `preflight.mjs`) returns a **new** env. When `SETU_MINGW_BIN` is set and non-blank, that value goes first on `PATH`, joined with `;` on win32 and `:` elsewhere.
   - Windows env keys are case-insensitive. Find the existing `Path`/`PATH` key and reuse its exact name.
   - Never mutate `process.env`.
3. **The remediation text is fixed.** A test pins every line:

   ```
   Setu dev: the Rust toolchain is x86_64-pc-windows-gnu, but the MinGW-w64 runtime libraries were not found.
   Either switch to MSVC (matches CI):
     1. Install Visual Studio Build Tools with "Desktop development with C++".
     2. rustup default stable-x86_64-pc-windows-msvc
   Or finish the GNU setup:
     1. Install WinLibs MinGW-w64 (UCRT, POSIX threads, SEH): https://winlibs.com/
     2. Put its mingw64\bin first on PATH, or set SETU_MINGW_BIN to that folder.
     3. Check: gcc --version, and gcc -print-file-name=libmingwex.a prints a full path.
   ```

   Use the actual host triple in the first line. Add one more line that names what was missing: `gcc was not found on PATH.` or `gcc could not find libmingwex.a.`
4. **`dev.mjs` exports `main({ argv, env, platform, probe, launch, fileExists })`.** Every dependency can be injected; the defaults use `execFile` with argument arrays and never a shell string. The steps:
   1. Get the host from the `host:` line of `rustc -vV`.
   2. Build `childEnv = withMingwBin(env, platform)`.
   3. On a GNU host only, probe `gcc -print-file-name=libmingwex.a` with `childEnv`. If gcc is missing or the probe fails, `gccPath = null`.
   4. Run `preflight`. If it fails, print the remediation to stderr and exit 1.
   5. Otherwise launch `process.execPath` with `[<repo>/node_modules/@tauri-apps/cli/tauri.js, "dev", ...argv]`, `childEnv` and `stdio: "inherit"`, and exit with the child's code.
   6. If `rustc` itself is missing, print `Setu dev: rustc was not found. Install Rust from https://rustup.rs/` and exit 1.
5. **README:**
   - Rewrite the intro: Setu Desktop is the Tauri v2 desktop app for Windows, macOS and Linux. Keep the existing preview, screens and journeys links.
   - Fix the "plain library" sentence: the core and the app shell exist.
   - Add `## Windows development` after "Build the native core". It covers:
     - **MSVC (recommended, matches CI)**, with the two steps;
     - **GNU**, with the WinLibs steps and `SETU_MINGW_BIN`;
     - `npm run dev:desktop` as the checked entry point (`npm run tauri dev` still works for anyone already set up);
     - the expected `.rsrc merge failure` warning.

   No machine-specific absolute paths.
6. **`package.json`:** add only `"dev:desktop"`. No new dependencies.

## 4. TDD: write these tests first, see them fail, then implement

`scripts/dev/preflight.test.mjs`:

- **Non-GNU hosts** (`x86_64-pc-windows-msvc`, `x86_64-unknown-linux-gnu`, `aarch64-apple-darwin`) → `ok`, even with `gccPath: null`.
- **GNU host failures:**
  - `gccPath: null` → not ok, and the text contains `gcc was not found on PATH.`;
  - `mingwexPath: "libmingwex.a"` (bare) → not ok, and the text contains `gcc could not find libmingwex.a.`;
  - an absolute path for which `fileExists` returns false → not ok.
- **GNU host success:** both probes present and the file exists → `ok`.
- **Remediation text:** the first line names the given triple, and every fixed line from §3.3 is present.
- **`isWindowsGnu`:** true for `x86_64-pc-windows-gnu` and `aarch64-pc-windows-gnullvm`; false for MSVC and Linux `-gnu`.
- **`withMingwBin`:**
  - win32 with `Path` → that key gets the prefix with `;`, and no second `PATH` key appears;
  - Linux → `:`;
  - blank or unset `SETU_MINGW_BIN` → the result equals the input;
  - the input object is not mutated.
- **`main` with injected fakes:**
  - GNU host with no gcc → exit 1, `launch` never called, remediation on stderr;
  - MSVC host → `launch` called once with `tauri.js`, `dev` and the passed-through argv, and gcc is never probed;
  - missing `rustc` → exit 1 with the rustup message.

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

All three CI jobs must be green on the PR head. `tests/corporate_commands.rs` has a known intermittent failure (UK-07). If it fails, re-run once and say so in the PR, but never weaken or skip it.

Don't use any of these: `eslint-disable`, a shell string in `exec`/`spawn`, or a new npm dependency.

**Manual check** (required, on your Windows GNU machine):

1. In a shell **without** WinLibs on `PATH`, run `npm run dev:desktop` and paste the output; it should be the remediation and exit 1.
2. With `SETU_MINGW_BIN` set to your WinLibs `mingw64\bin`, run it again; the app should start. Paste the first lines and the status strip state.

## 6. Karpathy pillars (enforced at review)

1. **Think before coding.** The PR opens with `## Assumptions & Trade-offs`: why Node and not PowerShell, why the bare-name check, and why non-GNU hosts skip the probe.
2. **Simplicity first.** One pure module, one CLI, one test file. Each script stays under ~120 lines.
3. **Surgical changes.** Touch only §2. Branch from the latest **`develop`** as `bugfix/BF-02-windows-gnu-dev`, with atomic commits:
   - `test(desktop): …` red
   - `fix(desktop): …` green
   - `docs: …` the README
4. **Goal-driven TDD.** Commit the failing tests first. Paste the red excerpt, the green gate output, the CI links and both manual outputs into the PR.

## 7. PR and hard stop

Open one PR **against `develop`** titled `fix(desktop): BF-02 Windows GNU dev preflight and setup docs`, with this body:

```
Fixes #53

Ticket: BF-02 (docs/TDD_TICKETS.md §5b)

## Assumptions & Trade-offs
- …

## What changed
- one line per file

## Test evidence
- red, green, CI links, counts, both manual outputs (no MinGW; SETU_MINGW_BIN set)

## Out of scope (left for later tickets)
- a Windows GNU CI job, moving CI off MSVC, UK-07
```

Then stop immediately. Don't start UK-07, don't edit `docs/`, and don't merge.
