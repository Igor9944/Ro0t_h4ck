"use strict";

const { createHash } = require("node:crypto");
const { execFile } = require("node:child_process");
const { promisify } = require("node:util");

const execFileAsync = promisify(execFile);

function verifySha256(data, expected) {
  if (!/^[a-f0-9]{64}$/i.test(expected)) {
    throw new Error("The release manifest contains an invalid SHA-256 digest.");
  }
  const actual = createHash("sha256").update(data).digest("hex");
  if (actual !== expected.toLowerCase()) {
    throw new Error(`SHA-256 mismatch: expected ${expected.toLowerCase()}, got ${actual}.`);
  }
  return actual;
}

async function verifyBinary(binaryPath, version) {
  let stdout;
  try {
    ({ stdout } = await execFileAsync(binaryPath, ["--version"], {
      encoding: "utf8",
      timeout: 10000,
      windowsHide: true
    }));
  } catch (error) {
    throw new Error(`Downloaded binary failed its --version check: ${error.message}`);
  }

  if (stdout.trim() !== `ro0t ${version}`) {
    throw new Error(`Downloaded binary reported an unexpected version: ${stdout.trim() || "(empty output)"}.`);
  }
}

module.exports = { verifyBinary, verifySha256 };
