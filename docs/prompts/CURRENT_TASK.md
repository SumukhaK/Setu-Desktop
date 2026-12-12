# Builder prompt · DT-17 · Packaging and daemon sidecar

You are the builder for one ticket in `SumukhaK/Setu-Desktop`. Do this ticket only, open one PR, then stop.

## 0. Read first (in this order, nothing else)

1. `docs/CODEBASE_MEMORY.md` (AD-6, AD-7 and especially AD-8).
2. `docs/TDD_TICKETS.md` §5 "DT-17".
3. `README.md` "Build the native core" and "Real-daemon smoke test".
4. Tauri v2 sidecar docs: https://v2.tauri.app/develop/sidecar/ (the `externalBin` naming rule) and `tauri build --help` (`--config`, `--bundles`).
5. The code you'll use or change: `src-tauri/Cargo.toml`, `src-tauri/tauri.conf.json`, `src-tauri/src/app/status.rs` (`resolve_daemon_path`), `.github/workflows/ci.yml`, `package.json`, `.gitignore`.

**Facts this ticket relies on (verified by the architect on 2026-12-12 against `develop` @ `4c95ec4` and SDK tag `v1.1.0` @ `921adedf1b4b30f24abb8a92bcc9b7b27ff619f5`):**

- **There are no downloadable `setu-daemon` release assets to fetch.** The SDK repo has no release workflow; CI already builds the daemon from source (`e2e-linux` job). So "fetch" in the ticket means: check out the SDK at the pinned commit and build it.
- `setu-daemon` is pure Go (no cgo). With `CGO_ENABLED=0 GOTOOLCHAIN=go1.24.7 go build -trimpath -buildvcs=false -ldflags="-s -w" -o <out> ./cmd/setu-daemon`, run in `<sdk>/core`, the build is **byte-for-byte reproducible**: the same SHA-256 from two builds and from two separate clones. The SHA-256 for each target (from a Linux host):

  | Rust target triple | GOOS/GOARCH | SHA-256 |
  |---|---|---|
  | `x86_64-pc-windows-msvc` | windows/amd64 | `bf1834c077ed951344efc36aa49fe5760735ef38a43a7120966683f0a068e5ab` |
  | `x86_64-unknown-linux-gnu` | linux/amd64 | `25318fd0f1303501242aea0f1e7c12d52e9210c2d6eb3497ec0ef5d1a0d0570a` |
  | `aarch64-unknown-linux-gnu` | linux/arm64 | `ce8a5c072a04acc62fa743af65acf9f6e663d12b01fc7fa495eb9c942261c403` |
  | `x86_64-apple-darwin` | darwin/amd64 | `96dec912d99fc69e498d87aa573e9e99ef9cbfa94e8f922db17612c4b1ab0858` |
  | `aarch64-apple-darwin` | darwin/arm64 | `03165aaaec980218fa999aeffcc82ebbcf63a11b6193d1055511e64c23a76133` |

- **`externalBin` in `tauri.conf.json` would break every gate.** `tauri-build` runs inside plain `cargo build`/`clippy`/`test` and fails with `` resource path `binaries/setu-daemon-x86_64-unknown-linux-gnu` doesn't exist `` (AD-8). An overlay config passed only to the bundle command works: `tauri build --config src-tauri/tauri.bundle.conf.json` with `{"bundle":{"active":true,"externalBin":["binaries/setu-daemon"]}}`. Plain `cargo build` stays green without the binary.
- With the overlay and the sidecar present, `tauri build --bundles deb` produced a `.deb` where `usr/bin/setu-daemon` sits **next to** `usr/bin/setu-desktop`, with the triple stripped. `resolve_daemon_path` already looks for `setu-daemon[.exe]` next to the executable, so **no Rust path change is needed**. Tauri places Windows sidecars next to the `.exe` and macOS sidecars in `Contents/MacOS/` next to the main binary, so this holds on every OS.
- **Bug found in that test bundle: the three test fakes ship to users.** The `.deb` also contained `usr/bin/fake-setu-daemon`, `usr/bin/fake-adb` and `usr/bin/fake-idp`, because Tauri bundles every `[[bin]]` target. The architect verified this fix:
  - Add `required-features = ["test-support"]` to the three fake `[[bin]]` entries.
  - Add `[features] test-support = []`.
  - Add a self dev-dependency so tests still build them: `setu_desktop = { path = ".", features = ["test-support"] }`.

  After the fix, plain `cargo test` and `cargo clippy --all-targets` still build the fakes and pass (the tests use `CARGO_BIN_EXE_fake-*`), and the `.deb` holds only `setu-desktop` and `setu-daemon`.

## 1. Goal

`npm run bundle` builds a release installer for the host OS. The installer carries the checksummed `setu-daemon` v1.1.0 next to the app, so a fresh install starts the daemon with no `SETU_DAEMON_PATH`. No test binary ever ships. Every existing gate keeps working with no daemon binary present.

Out of scope:

- Code signing, notarization, auto-update, store packaging, an installer UI or branding beyond the existing icons.
- Bundling `setu` or `genadb-testidp` (only the daemon ships).
- Changing how the daemon is resolved at runtime (`SETU_DAEMON_PATH` stays the dev override).
- UK-07, the corporate flake.

## 2. Files (change only these)

```
scripts/sidecar/daemon-pin.json         repo URL, tag, commit, Go toolchain, build flags, { triple: sha256 } (the §0 table)
scripts/sidecar/sidecar.mjs             pure helpers: goTargetOf(triple), sidecarFileName(triple), sha256Hex(bytes), verifyCommit, verifyDigest
scripts/sidecar/build-daemon.mjs        CLI: checkout/verify commit → go build → verify digest → write src-tauri/binaries/
scripts/sidecar/sidecar.test.mjs        node:test unit + CLI tests (injected build, no Go needed)
src-tauri/tauri.bundle.conf.json        overlay: bundle.active true + externalBin
src-tauri/Cargo.toml                    test-support feature, required-features on the fakes, self dev-dependency
src-tauri/src/app/status.rs             tests only: pin that the default name is exactly "setu-daemon" + EXE_SUFFIX (the sidecar name with the triple stripped)
package.json                            scripts: "sidecar", "bundle", "test:scripts"
.gitignore                              src-tauri/binaries/
.github/workflows/ci.yml                test:scripts in both gates jobs; sidecar digest check on Windows; deb bundle check in e2e-linux
README.md                               new "Build an installer" section
```

## 3. Decisions (fixed by the architect; do not reinterpret)

1. **Integrity is checked twice, and both checks are hard failures.**
   - The SDK checkout's `git rev-parse HEAD` must equal the pinned full commit. The tag alone is not trusted.
   - The built file's SHA-256 must equal the pin for its triple.

   On any mismatch:
   - delete the output file if it was written, and any temporary file;
   - print one line naming the expected and actual value;
   - exit non-zero.

   Never "update the pin" from the script, and never offer a flag to skip a check.
2. **Build, don't download.** `build-daemon.mjs` clones `https://github.com/SumukhaK/Setu` at tag `v1.1.0` (`git clone --depth 1 --branch v1.1.0`) into `src-tauri/target/setu-sdk/` (ignored, reused when its HEAD already matches). It runs the exact §0 build command with `GOTOOLCHAIN` from the pin, and with `GOOS`/`GOARCH` from the triple. `--sdk-dir <path>` uses an existing checkout instead, which is still commit-checked.
3. **The target triple** comes from `--target <triple>` if given. Otherwise it is the `host:` line of `rustc -vV`. A triple that is not in the pin fails with a message listing the supported triples.
4. **Output** is `src-tauri/binaries/setu-daemon-<triple>` plus `.exe` for `*-windows-*`. Write to a temporary name in the same folder, verify, then rename. On Unix, `chmod 0o755`.
5. **Node only, no new dependencies.** Use `node:child_process` (`execFile`, no shell, argument arrays), `node:crypto`, `node:fs`, `node:test`, `node:assert`. The CLI module exports `main({ pinPath, sdkDir, triple, outDir, build, git })` so tests inject `build` and `git`. The file is runnable through an `import.meta.url` entry check.
6. **package.json scripts:**
   - `"sidecar": "node scripts/sidecar/build-daemon.mjs"`
   - `"bundle": "npm run sidecar && tauri build --config src-tauri/tauri.bundle.conf.json"` (extra args pass through, e.g. `npm run bundle -- --bundles deb`)
   - `"test:scripts": "node --test \"scripts/**/*.test.mjs\""` (a bare `scripts/` directory argument does not run the files on Node 22)
7. **`tauri.conf.json` is not changed.** It keeps `bundle.active: false` and no `externalBin`. Only the overlay turns bundling on.
8. **The fakes never ship.** Use the exact Cargo change from §0. Do not move or rename the fake sources, and do not change any test that uses them.
9. **CI** stays three jobs, because the rulesets require exactly `gates-linux`, `gates-windows`, `e2e-linux`:
   - **Both gates jobs:** add `npm run test:scripts` after `npm test`.
   - **`gates-windows`:** add `actions/setup-go@v5` with `go-version: "1.24.7"` (`cache: false`), then `npm run sidecar`. This proves the pinned digest on a Windows host and the clone + commit check. No bundle here; it is too slow.
   - **`e2e-linux`:** after the smoke test:
     - run `npm run bundle -- --bundles deb`;
     - assert with `dpkg -c` that the `.deb` contains `usr/bin/setu-daemon` and `usr/bin/setu-desktop`, and no `fake-` entry;
     - fail the step otherwise.

     Reuse the job's existing Go setup.
10. **If the Windows-host digest differs from the pin** (for example, the Go toolchain embeds something host-specific), do not change the pin or the check. Stop and report the two digests in the PR.

## 4. TDD: write these tests first, see them fail, then implement

- **`scripts/sidecar/sidecar.test.mjs`:**
  - `goTargetOf` for all five triples, and an unknown triple throws listing the supported ones.
  - `sidecarFileName("x86_64-pc-windows-msvc")` → `setu-daemon-x86_64-pc-windows-msvc.exe`; the Linux and macOS names have no extension.
  - `sha256Hex` of `"abc"` is the known vector `ba7816bf…15ad`.
  - `verifyCommit` and `verifyDigest` accept a match and throw on a mismatch; the message holds both values.
  - **CLI with injected fakes** (temp dirs):
    - The fake git reports a different HEAD → `main` rejects, `build` is never called, and no file is in `outDir`.
    - The fake build writes bytes whose digest differs from a temp pin → `main` rejects, and neither the output nor the temp file is left.
    - Matching bytes and pin → exactly `setu-daemon-<triple>[.exe]` exists, with mode `0o755` on Unix.
  - `daemon-pin.json` has a 40-hex commit, tag `v1.1.0`, and five 64-hex digests.
- **`src-tauri/src/app/status.rs`** (unit): the fallback file name is exactly `"setu-daemon"` + `EXE_SUFFIX`. The existing test covers the directory; this one pins the base name the sidecar relies on.
- **Cargo:** no new Rust test. Evidence that the existing suite still builds the fakes is `cargo test` green with no `binaries/` folder present.

## 5. Gates (all must pass before you push)

From the repo root:

```
npm ci
npm run typecheck && npm run lint && npm run format:check && npm test && npm run test:scripts && npm run build
```

From `src-tauri/`, **with no `src-tauri/binaries/` folder**:

```
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

Then, on your Windows machine with Go 1.24.7 available (or let `GOTOOLCHAIN` fetch it):

```
npm run sidecar
npm run bundle
```

Report:
- the SHA-256 the script printed;
- the installer paths from `src-tauri/target/release/bundle/`;
- that the installed app folder contains `setu-daemon.exe` next to `setu-desktop.exe` and no `fake-*.exe`.

All three CI jobs must be green on the PR head. `tests/corporate_commands.rs` has a known intermittent failure (UK-07). If it fails, re-run once and say so in the PR, but never weaken or skip it.

Don't use any of these: `#[allow(...)]`, `unwrap()` outside tests, `eslint-disable`, `@ts-ignore` / `@ts-expect-error`, `any`, a shell string in `exec`, or a new npm dependency. If a gate fails for a reason you can't fix in code, stop and report the exact error.

**Manual check** (required; name the OS, or say why it was skipped):
1. Install the NSIS or MSI build on Windows.
2. Start it with no `SETU_DAEMON_PATH` and a Solo relay set in Settings.
3. Screenshot the status strip reaching Ready. That proves the bundled daemon was found and started.

## 6. Karpathy pillars (enforced at review)

1. **Think before coding.** The PR opens with `## Assumptions & Trade-offs`. Cover:
   - why the daemon is built and not downloaded;
   - why both the commit and the digest are pinned;
   - why an overlay config is used instead of `externalBin` in `tauri.conf.json`;
   - how the fakes are kept out of the bundle.
2. **Simplicity first.** One pure helper module, one CLI, one overlay file. Keep each script under ~150 lines. No bundler config beyond the overlay.
3. **Surgical changes.** Touch only §2. Branch from the latest **`develop`** as `feature/DT-17-daemon-sidecar`, with atomic commits:
   - `test(desktop): …` red
   - `feat(desktop): …` green
   - `ci: …` the workflow change
4. **Goal-driven TDD.** Commit the failing tests first. Paste the red excerpt, the green gate output and the CI links into the PR.

## 7. PR and hard stop

Open one PR **against `develop`** titled `feat(desktop): DT-17 packaging and daemon sidecar`, with this body:

```
Ticket: DT-17 (docs/TDD_TICKETS.md §5) · AD-8

## Assumptions & Trade-offs
- …

## What changed
- one line per file

## Test evidence
- red, green, CI links, Windows sidecar digest, installer paths, installed folder listing, manual check (OS, screenshot) or why it was skipped

## Out of scope (left for later tickets)
- signing/notarization, auto-update, bundling setu or genadb-testidp, UK-07
```

Then stop immediately. Don't start UK-07, don't edit `docs/`, and don't merge.
