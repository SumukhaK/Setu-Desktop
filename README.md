# Setu Desktop

Setu Desktop is the Tauri v2 desktop app for Windows, macOS and Linux. It pairs with the Setu phone app, carries ADB through the encrypted relay, and shows the live session's transport and connection state.

[Current workspace preview](docs/previews/current.png) · [Screen inventory and wireframes](docs/SCREENS.md) · [Canonical journeys and TDD acceptance tests](docs/JOURNEYS.md)

## Branches and merging

**Start every change from `develop` and open its pull request into `develop`.**

```
git checkout develop && git pull
git checkout -b feature/<ticket>-<short-name>   # or bugfix/, upkeep/
# ... commit, push, open a PR with base: develop
```

| Branch | Purpose | How changes get in |
|---|---|---|
| `develop` | Integration branch. All feature, bugfix and upkeep work lands here. | Pull request only |
| `main` | Default branch and releases. Moves only by a release PR from `develop`. | Pull request only (`develop` → `main`) |

GitHub rulesets (`protect-develop`, `protect-main`) enforce this on both branches. Nobody can bypass them, the owner included:

- **A pull request is required.** Direct pushes are rejected. No approving review is needed, so you can merge your own PR.
- **CI must be green before merge:** `gates-linux`, `gates-windows` and `e2e-linux`. Your branch does not have to be up to date with its base.
- **No force-pushes and no deleting the branch.**

A `Closes #N` line in a PR into `develop` does not close the issue when that PR merges. GitHub closes issues automatically only for PRs into the default branch (`main`), so close the issue by hand or list it in the release PR.

## Open the current prototype

Open `index.html` in a browser and use the scenario menu to review different SDK responses. Solo starts locally. Pair using the sample code shown in the pairing screen, or choose a saved device. Review **Android system pairing**, **Cancel a pending connection**, **Corporate presence**, and **Interrupted network path** in the scenario menu. Review **This Computer's Audit Log** and **Diagnostics** separately from the session workspace.

The wireframe uses fixtures. The canonical journeys specify which actions map directly to Setu-SDK v1.1.0 ([921aded](https://github.com/SumukhaK/Setu/commit/921aded)), which require native application work, and which depend on new SDK or organization services.

## Build the native core

The Rust native core and the Tauri app shell live in `src-tauri/`; the React UI lives in `src/`. You need a stable Rust toolchain.

```sh
cd src-tauri
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

For the device-lab-only Android 11+ debugger pairing UI, build and run with `VITE_SETU_ADB_PAIR=1 npm run tauri dev`.

## Windows development

MSVC is the recommended toolchain and matches CI. Install Visual Studio Build Tools with **Desktop development with C++**, then switch the default toolchain:

```sh
rustup default stable-x86_64-pc-windows-msvc
```

The GNU toolchain also works. Install WinLibs MinGW-w64 (UCRT, POSIX threads, SEH) from https://winlibs.com/ and put its `mingw64\bin` first on `PATH`, or set `SETU_MINGW_BIN` to that folder. Check the setup with:

```sh
gcc --version
where ld
```

Use `npm run dev:desktop` to start the app. It reads the Rust host, and on a GNU host it checks that `gcc -print-file-name=libmingwex.a` resolves to an existing file. When the MinGW runtime is missing, it prints setup instructions and exits 1 instead of failing later with a linker dump. With MSVC it starts Tauri directly. `npm run tauri dev` still works when your setup is already correct.

On GNU, the build may print `.rsrc merge failure: multiple non-default manifests`. That warning is expected and harmless; the build continues.

## Real-daemon smoke test

`src-tauri/tests/e2e_real_daemon.rs` drives the Rust core against a real Setu-SDK v1.1.0 relay, phone agent and daemon. It reports a skip unless `SETU_E2E_BIN_DIR` is set, so the ordinary `cargo test` run stays fast. To run it locally, build the SDK binaries from the `v1.1.0` tag and point the test at them:

```sh
git clone --branch v1.1.0 --depth 1 https://github.com/SumukhaK/Setu.git ../Setu
cd ../Setu/core && go build -o "$HOME/setu-bin" ./cmd/setu ./cmd/setu-daemon
cd -
cd src-tauri && SETU_E2E_BIN_DIR="$HOME/setu-bin" cargo test --test e2e_real_daemon -- --nocapture
```

The test starts a loopback relay and phone agent, pairs by code, echoes a 24-byte ADB header through the tunnel, restarts the relay after a four-second outage, and checks stop, nickname, connect-by-id and forget. The same run is part of CI in `.github/workflows/ci.yml`.

## Build an installer

`npm run bundle` builds the checksummed `setu-daemon` v1.1.0 from the pinned SDK tag (reusing the checkout in `src-tauri/target/setu-sdk/`) into `src-tauri/binaries/`, then bundles the desktop app with the sidecar enabled through `src-tauri/tauri.bundle.conf.json`.

```sh
npm run bundle
```

Extra arguments pass through, e.g. `npm run bundle -- --bundles deb`. The installer is written to `src-tauri/target/release/bundle/`. No test binary ever ships: the fake bins are gated behind the `test-support` feature.

Work is tracked ticket by ticket in [docs/TDD_TICKETS.md](docs/TDD_TICKETS.md). Builders start from [docs/prompts/CURRENT_TASK.md](docs/prompts/CURRENT_TASK.md).

<details>
<summary>Historical walkthrough from before the SDK audit</summary>

This earlier recording includes concepts superseded by the current wireframes, including email verification, phone approval, and evidence sharing.

https://github.com/user-attachments/assets/262dec47-998c-41a3-8a8a-dccc3fd21296

[Chapters and transcript](docs/walkthrough/TRANSCRIPT.md) · [English captions](docs/walkthrough/setu-walkthrough.en.vtt) · [Download MP4](docs/walkthrough/setu-walkthrough.mp4)

</details>
