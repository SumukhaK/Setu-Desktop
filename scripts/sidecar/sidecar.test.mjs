import test from "node:test";
import assert from "node:assert/strict";
import { mkdir, mkdtemp, readdir, readFile, stat, writeFile } from "node:fs/promises";
import path from "node:path";
import { tmpdir } from "node:os";
import { fileURLToPath } from "node:url";

import { goTargetOf, sha256Hex, sidecarFileName, verifyCommit, verifyDigest } from "./sidecar.mjs";
import { main } from "./build-daemon.mjs";

const HERE = path.dirname(fileURLToPath(import.meta.url));
const TRIPLES = [
  "x86_64-pc-windows-msvc",
  "x86_64-pc-windows-gnu",
  "x86_64-unknown-linux-gnu",
  "aarch64-unknown-linux-gnu",
  "x86_64-apple-darwin",
  "aarch64-apple-darwin",
];
const PIN_COMMIT = "921adedf1b4b30f24abb8a92bcc9b7b27ff619f5";
const KNOWN_SHA256 = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";

async function writeJson(filePath, value) {
  await writeFile(filePath, JSON.stringify(value, null, 2));
}

test("goTargetOf maps every pinned triple to its GOOS/GOARCH", () => {
  assert.deepEqual(goTargetOf("x86_64-pc-windows-msvc"), {
    goos: "windows",
    goarch: "amd64",
  });
  assert.deepEqual(goTargetOf("x86_64-unknown-linux-gnu"), {
    goos: "linux",
    goarch: "amd64",
  });
  assert.deepEqual(goTargetOf("aarch64-unknown-linux-gnu"), {
    goos: "linux",
    goarch: "arm64",
  });
  assert.deepEqual(goTargetOf("x86_64-apple-darwin"), {
    goos: "darwin",
    goarch: "amd64",
  });
  assert.deepEqual(goTargetOf("aarch64-apple-darwin"), {
    goos: "darwin",
    goarch: "arm64",
  });
});

test("goTargetOf throws for an unknown triple and lists the supported ones", () => {
  assert.throws(
    () => goTargetOf("riscv64-unknown-linux-gnu"),
    (error) => {
      assert.match(error.message, /supported/);
      for (const triple of TRIPLES) {
        assert.ok(error.message.includes(triple), `message lists ${triple}`);
      }
      return true;
    },
  );
});

test("sidecarFileName appends .exe only for windows triples", () => {
  assert.equal(sidecarFileName("x86_64-pc-windows-msvc"), "setu-daemon-x86_64-pc-windows-msvc.exe");
  assert.equal(sidecarFileName("x86_64-unknown-linux-gnu"), "setu-daemon-x86_64-unknown-linux-gnu");
  assert.equal(sidecarFileName("x86_64-apple-darwin"), "setu-daemon-x86_64-apple-darwin");
});

test("sha256Hex hashes bytes", () => {
  assert.equal(sha256Hex(Buffer.from("abc")), KNOWN_SHA256);
});

test("verifyCommit accepts a match and rejects a mismatch with both values", () => {
  assert.doesNotThrow(() => verifyCommit(PIN_COMMIT, PIN_COMMIT));
  assert.throws(
    () => verifyCommit(PIN_COMMIT, "0".repeat(40)),
    (error) => {
      assert.ok(error.message.includes(PIN_COMMIT), error.message);
      assert.ok(error.message.includes("0".repeat(40)), error.message);
      return true;
    },
  );
});

test("verifyDigest accepts a match and rejects a mismatch with both values", () => {
  const digest = "b".repeat(64);
  assert.doesNotThrow(() => verifyDigest(digest, digest));
  assert.throws(
    () => verifyDigest(digest, "c".repeat(64)),
    (error) => {
      assert.ok(error.message.includes(digest), error.message);
      assert.ok(error.message.includes("c".repeat(64)), error.message);
      return true;
    },
  );
});

test("main rejects when the checkout HEAD differs from the pin, without building", async () => {
  const work = await mkdtemp(path.join(tmpdir(), "dt17-"));
  const pinPath = path.join(work, "pin.json");
  await writeJson(pinPath, {
    repo: "https://github.com/SumukhaK/Setu",
    tag: "v1.1.0",
    commit: PIN_COMMIT,
    digests: { "x86_64-pc-windows-msvc": "b".repeat(64) },
  });
  let buildCalled = false;
  await assert.rejects(
    main({
      pinPath,
      sdkDir: work,
      outDir: work,
      triple: "x86_64-pc-windows-msvc",
      git: async () => ({ stdout: "0".repeat(40) + "\n" }),
      build: async () => {
        buildCalled = true;
      },
    }),
    (error) => {
      assert.ok(error instanceof Error);
      assert.ok(error.message.includes(PIN_COMMIT), error.message);
      return true;
    },
  );
  assert.equal(buildCalled, false);
  const files = await readdir(work);
  assert.deepEqual(
    files.filter((name) => name.startsWith("setu-daemon")),
    [],
  );
});

test("main rejects on a digest mismatch and leaves no file in outDir", async () => {
  const work = await mkdtemp(path.join(tmpdir(), "dt17-"));
  const pinPath = path.join(work, "pin.json");
  await writeJson(pinPath, {
    repo: "https://github.com/SumukhaK/Setu",
    tag: "v1.1.0",
    commit: PIN_COMMIT,
    digests: { "x86_64-pc-windows-msvc": "b".repeat(64) },
  });
  const outDir = path.join(work, "out");
  await mkdir(outDir);
  let buildCalled = false;
  await assert.rejects(
    main({
      pinPath,
      sdkDir: work,
      outDir,
      triple: "x86_64-pc-windows-msvc",
      git: async () => ({ stdout: PIN_COMMIT + "\n" }),
      build: async ({ out }) => {
        buildCalled = true;
        await writeFile(out, Buffer.from("not-the-pinned-daemon"));
      },
    }),
    (error) => {
      assert.ok(error instanceof Error);
      assert.ok(error.message.includes("b".repeat(64)), error.message);
      assert.ok(
        error.message.includes(sha256Hex(Buffer.from("not-the-pinned-daemon"))),
        error.message,
      );
      return true;
    },
  );
  assert.equal(buildCalled, true);
  const files = await readdir(outDir);
  assert.deepEqual(files, []);
});

test("main writes the verified sidecar when bytes and pin match", async () => {
  const work = await mkdtemp(path.join(tmpdir(), "dt17-"));
  const pinPath = path.join(work, "pin.json");
  const daemonBytes = Buffer.from("daemon-bytes");
  await writeJson(pinPath, {
    repo: "https://github.com/SumukhaK/Setu",
    tag: "v1.1.0",
    commit: PIN_COMMIT,
    digests: { "x86_64-pc-windows-msvc": sha256Hex(daemonBytes) },
  });
  const outDir = path.join(work, "out");
  await mkdir(outDir);
  await main({
    pinPath,
    sdkDir: work,
    outDir,
    triple: "x86_64-pc-windows-msvc",
    git: async () => ({ stdout: PIN_COMMIT + "\n" }),
    build: async ({ out }) => {
      await writeFile(out, daemonBytes);
    },
  });
  const files = await readdir(outDir);
  assert.deepEqual(files, ["setu-daemon-x86_64-pc-windows-msvc.exe"]);
  if (process.platform !== "win32") {
    const info = await stat(path.join(outDir, files[0]));
    assert.equal(info.mode & 0o777, 0o755);
  }
});

test("daemon-pin.json has a 40-hex commit, tag v1.1.0 and six 64-hex digests", async () => {
  const pinPath = path.join(HERE, "daemon-pin.json");
  const pin = JSON.parse(await readFile(pinPath, "utf8"));
  assert.match(pin.commit, /^[0-9a-f]{40}$/);
  assert.equal(pin.tag, "v1.1.0");
  assert.equal(Object.keys(pin.digests).length, 6);
  for (const digest of Object.values(pin.digests)) {
    assert.match(digest, /^[0-9a-f]{64}$/);
  }
});

test("the windows-gnu triple builds the same windows/amd64 bytes as msvc", async () => {
  const pin = JSON.parse(await readFile(path.join(HERE, "daemon-pin.json"), "utf8"));
  assert.deepEqual(goTargetOf("x86_64-pc-windows-gnu"), goTargetOf("x86_64-pc-windows-msvc"));
  assert.equal(pin.digests["x86_64-pc-windows-gnu"], pin.digests["x86_64-pc-windows-msvc"]);
  assert.equal(sidecarFileName("x86_64-pc-windows-gnu"), "setu-daemon-x86_64-pc-windows-gnu.exe");
});

test("main removes a partial temp file when the go build fails", async () => {
  const work = await mkdtemp(path.join(tmpdir(), "dt17-"));
  const outDir = path.join(work, "out");
  const pinPath = path.join(work, "pin.json");
  await writeJson(pinPath, {
    repo: "https://github.com/SumukhaK/Setu",
    tag: "v1.1.0",
    commit: PIN_COMMIT,
    digests: { "x86_64-pc-windows-msvc": "b".repeat(64) },
  });
  await assert.rejects(
    main({
      pinPath,
      sdkDir: work,
      outDir,
      triple: "x86_64-pc-windows-msvc",
      git: async () => ({ stdout: PIN_COMMIT + "\n" }),
      build: async ({ out }) => {
        await writeFile(out, "partial");
        throw new Error("go build failed");
      },
    }),
    /go build failed/,
  );
  assert.deepEqual(await readdir(outDir), []);
});
