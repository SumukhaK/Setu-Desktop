import path from "node:path";

const RUSTUP_MSVC = "stable-x86_64-pc-windows-msvc";

export function isWindowsGnu(triple) {
  return triple.endsWith("-pc-windows-gnu") || triple.endsWith("-pc-windows-gnullvm");
}

function remediation(hostTriple, missing) {
  return [
    `Setu dev: the Rust toolchain is ${hostTriple}, but the MinGW-w64 runtime libraries were not found.`,
    "Either switch to MSVC (matches CI):",
    '  1. Install Visual Studio Build Tools with "Desktop development with C++".',
    `  2. rustup default ${RUSTUP_MSVC}`,
    "Or finish the GNU setup:",
    "  1. Install WinLibs MinGW-w64 (UCRT, POSIX threads, SEH): https://winlibs.com/",
    "  2. Put its mingw64\\bin first on PATH, or set SETU_MINGW_BIN to that folder.",
    "  3. Check: gcc --version, and gcc -print-file-name=libmingwex.a prints a full path.",
    missing,
  ].join("\n");
}

export function preflight({ hostTriple, gccPath, mingwexPath, fileExists }) {
  if (!isWindowsGnu(hostTriple)) {
    return { ok: true };
  }
  if (gccPath === null) {
    return {
      ok: false,
      remediation: remediation(hostTriple, "gcc was not found on PATH."),
    };
  }
  if (
    typeof mingwexPath !== "string" ||
    !path.win32.isAbsolute(mingwexPath) ||
    !fileExists(mingwexPath)
  ) {
    return {
      ok: false,
      remediation: remediation(hostTriple, "gcc could not find libmingwex.a."),
    };
  }
  return { ok: true };
}

export function withMingwBin(env, platform) {
  const bin = typeof env.SETU_MINGW_BIN === "string" ? env.SETU_MINGW_BIN.trim() : "";
  if (bin === "") {
    return { ...env };
  }
  const separator = platform === "win32" ? ";" : ":";
  const pathKey =
    Object.keys(env).find((key) => key.toLowerCase() === "path") ??
    (platform === "win32" ? "Path" : "PATH");
  const current = env[pathKey] ?? "";
  return { ...env, [pathKey]: current === "" ? bin : `${bin}${separator}${current}` };
}
