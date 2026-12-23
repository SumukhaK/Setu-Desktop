import { execFile } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import process from "node:process";
import { pathToFileURL } from "node:url";

import { goTargetOf, sha256Hex, sidecarFileName, verifyCommit, verifyDigest } from "./sidecar.mjs";

const DEFAULT_PIN_PATH = "scripts/sidecar/daemon-pin.json";
const DEFAULT_SDK_DIR = "src-tauri/target/setu-sdk";
const DEFAULT_OUT_DIR = "src-tauri/binaries";

function parseArgs(argv) {
  const options = {};
  for (let index = 0; index < argv.length; index++) {
    if (argv[index] === "--target" && index + 1 < argv.length) {
      options.triple = argv[++index];
    } else if (argv[index] === "--sdk-dir" && index + 1 < argv.length) {
      options.sdkDir = argv[++index];
    }
  }
  return options;
}

function execFilePromise(file, args, options = {}) {
  return new Promise((resolve, reject) => {
    execFile(file, args, options, (error, stdout) => {
      if (error) {
        reject(error);
      } else {
        resolve(stdout);
      }
    });
  });
}

async function hostTriple() {
  const stdout = await execFilePromise("rustc", ["-vV"]);
  const match = stdout.toString().match(/^host: (\S+)$/m);
  if (!match) {
    throw new Error("cannot determine the host target triple from rustc -vV");
  }
  return match[1];
}

async function readJson(filePath) {
  return JSON.parse(await fs.promises.readFile(filePath, "utf8"));
}

async function exists(filePath) {
  try {
    await fs.promises.access(filePath);
    return true;
  } catch {
    return false;
  }
}

async function defaultGit(args, cwd) {
  const stdout = await execFilePromise("git", args, { cwd });
  return { stdout };
}

async function runGit(git, args, cwd) {
  const result = await git(args, cwd);
  return result.stdout.trim();
}

async function defaultBuild({ cwd, args, env }) {
  await execFilePromise("go", args, { cwd, env });
}

/**
 * Build the pinned setu-daemon for one target triple.
 * `build` and `git` are injectable for tests.
 */
export async function main(input = {}) {
  const options = { ...parseArgs(process.argv.slice(2)), ...input };
  const pinPath = options.pinPath ?? DEFAULT_PIN_PATH;
  const sdkDir = options.sdkDir ?? DEFAULT_SDK_DIR;
  const outDir = path.resolve(options.outDir ?? DEFAULT_OUT_DIR);
  const triple = options.triple ?? (await hostTriple());
  const pin = await readJson(pinPath);
  const target = goTargetOf(triple);
  if (!(triple in pin.digests)) {
    throw new Error(`no pinned digest for target triple ${triple}`);
  }

  const git = options.git ?? defaultGit;
  if (!(await exists(sdkDir))) {
    await git(["clone", "--depth", "1", "--branch", pin.tag, pin.repo, sdkDir]);
  }
  const head = (await runGit(git, ["rev-parse", "HEAD"], sdkDir)).trim();
  verifyCommit(pin.commit, head);

  const tempPath = path.join(outDir, `.setu-daemon-${triple}.tmp`);
  const finalPath = path.join(outDir, sidecarFileName(triple));
  await fs.promises.mkdir(outDir, { recursive: true });
  const args = [
    "build",
    ...(pin.buildFlags ?? []),
    "-ldflags",
    pin.ldflags ?? "",
    "-o",
    tempPath,
    "./cmd/setu-daemon",
  ];
  const env = {
    ...process.env,
    CGO_ENABLED: "0",
    GOTOOLCHAIN: pin.goToolchain,
    GOOS: target.goos,
    GOARCH: target.goarch,
  };
  const build = options.build ?? defaultBuild;
  try {
    await build({ cwd: path.join(sdkDir, "core"), args, out: tempPath, env });
  } catch (error) {
    await fs.promises.rm(tempPath, { force: true });
    throw error;
  }

  const bytes = await fs.promises.readFile(tempPath);
  const actual = sha256Hex(bytes);
  try {
    verifyDigest(pin.digests[triple], actual);
  } catch (error) {
    await fs.promises.rm(tempPath, { force: true });
    await fs.promises.rm(finalPath, { force: true });
    throw error;
  }
  if (process.platform !== "win32") {
    await fs.promises.chmod(tempPath, 0o755);
  }
  await fs.promises.rename(tempPath, finalPath);
  console.log(`${sidecarFileName(triple)} sha256 ${actual}`);
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  main().catch((error) => {
    console.error(error.message);
    process.exit(1);
  });
}
