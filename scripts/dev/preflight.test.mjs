import test from "node:test";
import assert from "node:assert/strict";
import { tmpdir } from "node:os";
import path from "node:path";

import { isWindowsGnu, preflight, withMingwBin } from "./preflight.mjs";
import { main } from "./dev.mjs";

const GNU = "x86_64-pc-windows-gnu";
const FINDABLE = "C:\\winlibs\\mingw64\\lib\\libmingwex.a";

function gnuPreflight(overrides = {}) {
  return preflight({
    hostTriple: GNU,
    gccPath: "gcc",
    mingwexPath: FINDABLE,
    fileExists: () => true,
    ...overrides,
  });
}

function captureStderr(t) {
  const chunks = [];
  t.mock.method(process.stderr, "write", (chunk) => {
    chunks.push(String(chunk));
    return true;
  });
  return () => chunks.join("");
}

test("every non-GNU host passes without looking at the probes", () => {
  for (const hostTriple of [
    "x86_64-pc-windows-msvc",
    "x86_64-unknown-linux-gnu",
    "aarch64-apple-darwin",
  ]) {
    let probed = false;
    assert.deepEqual(
      preflight({
        hostTriple,
        gccPath: null,
        mingwexPath: null,
        fileExists: () => {
          probed = true;
          return true;
        },
      }),
      { ok: true },
      hostTriple,
    );
    assert.equal(probed, false, hostTriple);
  }
});

test("a GNU host without gcc fails and names the missing gcc", () => {
  const result = gnuPreflight({ gccPath: null, mingwexPath: null });
  assert.equal(result.ok, false);
  assert.match(result.remediation, /gcc was not found on PATH\./);
});

test("a bare libmingwex.a fails because gcc could not find it", () => {
  const result = gnuPreflight({ mingwexPath: "libmingwex.a" });
  assert.equal(result.ok, false);
  assert.match(result.remediation, /gcc could not find libmingwex\.a\./);
});

test("an absolute libmingwex.a that does not exist fails", () => {
  const result = gnuPreflight({ fileExists: () => false });
  assert.equal(result.ok, false);
  assert.match(result.remediation, /gcc could not find libmingwex\.a\./);
});

test("a GNU host with both probes and the library passes", () => {
  assert.deepEqual(gnuPreflight(), { ok: true });
});

test("the remediation pins the fixed lines and the actual host triple", () => {
  const result = gnuPreflight({ gccPath: null, mingwexPath: null });
  assert.equal(result.ok, false);
  const lines = result.remediation.split("\n");
  assert.equal(
    lines[0],
    "Setu dev: the Rust toolchain is x86_64-pc-windows-gnu, but the MinGW-w64 runtime libraries were not found.",
  );
  for (const line of [
    "Either switch to MSVC (matches CI):",
    '  1. Install Visual Studio Build Tools with "Desktop development with C++".',
    "  2. rustup default stable-x86_64-pc-windows-msvc",
    "Or finish the GNU setup:",
    "  1. Install WinLibs MinGW-w64 (UCRT, POSIX threads, SEH): https://winlibs.com/",
    "  2. Put its mingw64\\bin first on PATH, or set SETU_MINGW_BIN to that folder.",
    "  3. Check: gcc --version, and gcc -print-file-name=libmingwex.a prints a full path.",
  ]) {
    assert.ok(lines.includes(line), `missing line: ${line}`);
  }
  assert.equal(lines.at(-1), "gcc was not found on PATH.");
});

test("isWindowsGnu matches both GNU Windows triples only", () => {
  assert.equal(isWindowsGnu("x86_64-pc-windows-gnu"), true);
  assert.equal(isWindowsGnu("aarch64-pc-windows-gnullvm"), true);
  assert.equal(isWindowsGnu("x86_64-pc-windows-msvc"), false);
  assert.equal(isWindowsGnu("x86_64-unknown-linux-gnu"), false);
});

test("withMingwBin prepends to the existing Path key on win32", () => {
  const input = { Path: "C:\\Windows", SETU_MINGW_BIN: "C:\\winlibs\\mingw64\\bin" };
  const env = withMingwBin(input, "win32");
  assert.equal(env.Path, "C:\\winlibs\\mingw64\\bin;C:\\Windows");
  assert.equal(Object.keys(env).filter((key) => key.toLowerCase() === "path").length, 1);
  assert.deepEqual(input, {
    Path: "C:\\Windows",
    SETU_MINGW_BIN: "C:\\winlibs\\mingw64\\bin",
  });
});

test("withMingwBin joins with a colon off win32", () => {
  const env = withMingwBin({ PATH: "/usr/bin", SETU_MINGW_BIN: "/opt/mingw/bin" }, "linux");
  assert.equal(env.PATH, "/opt/mingw/bin:/usr/bin");
});

test("a blank or unset SETU_MINGW_BIN leaves the env alone", () => {
  const plain = { PATH: "/usr/bin" };
  assert.deepEqual(withMingwBin(plain, "linux"), plain);

  const blank = { PATH: "/usr/bin", SETU_MINGW_BIN: "  " };
  assert.deepEqual(withMingwBin(blank, "linux"), blank);
});

test("main stops with the remediation when a GNU host has no gcc", async (t) => {
  const stderr = captureStderr(t);
  let launched = false;
  const code = await main({
    argv: [],
    env: {},
    platform: "win32",
    probe: async (file) => {
      if (file === "rustc") {
        return "rustc 1.100.0\nhost: x86_64-pc-windows-gnu\n";
      }
      throw new Error("spawn gcc ENOENT");
    },
    launch: async () => {
      launched = true;
      return 0;
    },
    fileExists: () => true,
  });
  assert.equal(code, 1);
  assert.equal(launched, false);
  assert.match(stderr(), /Setu dev: the Rust toolchain is x86_64-pc-windows-gnu/);
  assert.match(stderr(), /gcc was not found on PATH\./);
});

test("main launches tauri dev on MSVC without probing gcc", async () => {
  const probed = [];
  let launched = null;
  const code = await main({
    argv: ["--", "--no-watch"],
    env: { Path: "C:\\Windows" },
    platform: "win32",
    probe: async (file, args) => {
      probed.push({ file, args });
      return "rustc 1.100.0\nhost: x86_64-pc-windows-msvc\n";
    },
    launch: async (command, args, options) => {
      launched = { command, args, options };
      return 0;
    },
    fileExists: () => {
      throw new Error("fileExists must not be called on a non-GNU host");
    },
  });
  assert.equal(code, 0);
  assert.deepEqual(
    probed.map((entry) => entry.file),
    ["rustc"],
  );
  assert.equal(launched.command, process.execPath);
  assert.match(launched.args[0], /@tauri-apps[\\/]cli[\\/]tauri\.js$/);
  assert.equal(launched.args[1], "dev");
  assert.deepEqual(launched.args.slice(2), ["--", "--no-watch"]);
  assert.equal(launched.options.stdio, "inherit");
  assert.deepEqual(launched.options.env, { Path: "C:\\Windows" });
});

test("main stops with the rustup message when rustc is missing", async (t) => {
  const stderr = captureStderr(t);
  let launched = false;
  const code = await main({
    argv: [],
    env: {},
    platform: "win32",
    probe: async () => {
      throw new Error("spawn rustc ENOENT");
    },
    launch: async () => {
      launched = true;
      return 0;
    },
    fileExists: () => true,
  });
  assert.equal(code, 1);
  assert.equal(launched, false);
  assert.match(
    stderr(),
    /Setu dev: rustc was not found\. Install Rust from https:\/\/rustup\.rs\//,
  );
});

test("main's default file check rejects a libmingwex.a path that does not exist", async (t) => {
  const stderr = captureStderr(t);
  let launched = false;
  const missing = path.join(tmpdir(), "setu-bf02-missing", "libmingwex.a");
  const code = await main({
    argv: [],
    env: {},
    platform: "win32",
    probe: async (file) => (file === "rustc" ? "host: x86_64-pc-windows-gnu\n" : `${missing}\n`),
    launch: async () => {
      launched = true;
      return 0;
    },
  });
  assert.equal(code, 1);
  assert.equal(launched, false);
  assert.match(stderr(), /gcc could not find libmingwex\.a\./);
});
