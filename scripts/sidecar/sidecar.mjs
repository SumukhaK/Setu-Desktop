import { createHash } from "node:crypto";

const GO_TARGETS = {
  "x86_64-pc-windows-msvc": { goos: "windows", goarch: "amd64" },
  // The Go build ignores the Rust ABI, so the GNU host gets the same bytes.
  "x86_64-pc-windows-gnu": { goos: "windows", goarch: "amd64" },
  "x86_64-unknown-linux-gnu": { goos: "linux", goarch: "amd64" },
  "aarch64-unknown-linux-gnu": { goos: "linux", goarch: "arm64" },
  "x86_64-apple-darwin": { goos: "darwin", goarch: "amd64" },
  "aarch64-apple-darwin": { goos: "darwin", goarch: "arm64" },
};

/** Maps a Rust target triple to the GOOS/GOARCH pair the Go build needs. */
export function goTargetOf(triple) {
  const target = GO_TARGETS[triple];
  if (target === undefined) {
    throw new Error(
      `unsupported target triple ${triple}; supported: ${Object.keys(GO_TARGETS).join(", ")}`,
    );
  }
  return target;
}

/** The bundled file name: `setu-daemon-<triple>`, with `.exe` on Windows. */
export function sidecarFileName(triple) {
  const name = `setu-daemon-${triple}`;
  return triple.includes("windows") ? `${name}.exe` : name;
}

/** SHA-256 of the bytes, hex encoded. */
export function sha256Hex(bytes) {
  return createHash("sha256").update(bytes).digest("hex");
}

/** Hard check: the checked-out SDK commit must equal the pinned commit. */
export function verifyCommit(expected, actual) {
  if (expected !== actual) {
    throw new Error(`commit mismatch: expected ${expected}, actual ${actual}`);
  }
}

/** Hard check: the built binary digest must equal the pinned digest. */
export function verifyDigest(expected, actual) {
  if (expected !== actual) {
    throw new Error(`digest mismatch: expected ${expected}, actual ${actual}`);
  }
}
