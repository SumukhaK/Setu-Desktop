import { execFile, spawn } from "node:child_process";
import { access } from "node:fs/promises";
import path from "node:path";
import process from "node:process";
import { fileURLToPath, pathToFileURL } from "node:url";

import { isWindowsGnu, preflight, withMingwBin } from "./preflight.mjs";

const HERE = path.dirname(fileURLToPath(import.meta.url));
const TAURI_CLI = path.resolve(HERE, "../../node_modules/@tauri-apps/cli/tauri.js");
const RUSTC_MISSING = "Setu dev: rustc was not found. Install Rust from https://rustup.rs/";

function probe(file, args, options = {}) {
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

function launch(command, args, options) {
  return new Promise((resolve, reject) => {
    const child = spawn(command, args, options);
    child.on("error", reject);
    child.on("exit", (code) => {
      resolve(code ?? 1);
    });
  });
}

async function fileExists(filePath) {
  try {
    await access(filePath);
    return true;
  } catch {
    return false;
  }
}

export async function main(input = {}) {
  const argv = input.argv ?? process.argv.slice(2);
  const env = input.env ?? process.env;
  const platform = input.platform ?? process.platform;
  const runProbe = input.probe ?? probe;
  const runLaunch = input.launch ?? launch;
  const exists = input.fileExists ?? fileExists;

  let hostTriple;
  try {
    const output = await runProbe("rustc", ["-vV"], { env });
    const match = String(output).match(/^host: (\S+)$/m);
    if (match === null) {
      console.error("Setu dev: could not read the host triple from rustc -vV.");
      return 1;
    }
    hostTriple = match[1];
  } catch {
    console.error(RUSTC_MISSING);
    return 1;
  }

  const childEnv = withMingwBin(env, platform);
  let gccPath = null;
  let mingwexPath = null;
  if (isWindowsGnu(hostTriple)) {
    try {
      const output = await runProbe("gcc", ["-print-file-name=libmingwex.a"], {
        env: childEnv,
      });
      mingwexPath = String(output).trim();
      gccPath = "gcc";
    } catch {
      // preflight reports the missing gcc with the fixed remediation.
    }
  }

  const result = preflight({ hostTriple, gccPath, mingwexPath, fileExists: exists });
  if (!result.ok) {
    console.error(result.remediation);
    return 1;
  }

  return await runLaunch(process.execPath, [TAURI_CLI, "dev", ...argv], {
    env: childEnv,
    stdio: "inherit",
  });
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  main()
    .then((code) => {
      process.exitCode = code;
    })
    .catch((error) => {
      console.error(error.message);
      process.exitCode = 1;
    });
}
