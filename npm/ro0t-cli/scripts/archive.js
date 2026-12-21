"use strict";

const { execFile } = require("node:child_process");
const fs = require("node:fs/promises");
const path = require("node:path");
const { promisify } = require("node:util");

const execFileAsync = promisify(execFile);
const TIMEOUT_MS = 30000;
const MAX_ARCHIVE_BYTES = 100 * 1024 * 1024;

/**
 * Windows ships bsdtar as tar.exe. Git for Windows can put a POSIX tar first
 * in PATH, and that build mishandles Windows drive-letter paths. Prefer the
 * system tar.exe on Windows and the native tar everywhere else.
 */
function tarCommand() {
  if (process.platform !== "win32") {
    return "tar";
  }
  const systemRoot = process.env.SystemRoot || "C:\\Windows";
  return path.join(systemRoot, "System32", "tar.exe");
}

const tarOptions = {
  encoding: "utf8",
  maxBuffer: 1024 * 1024,
  timeout: TIMEOUT_MS,
  windowsHide: true
};

async function listArchive(archivePath) {
  try {
    const [first, second] = await Promise.all([
      execFileAsync(tarCommand(), ["-tzf", archivePath], tarOptions),
      execFileAsync(tarCommand(), ["-tvzf", archivePath], tarOptions)
    ]);
    return {
      entries: first.stdout.split(/\r?\n/).filter(Boolean),
      details: second.stdout.split(/\r?\n/).filter(Boolean)
    };
  } catch (error) {
    throw new Error(`Unable to inspect the release archive: ${error.message}`);
  }
}

/**
 * Extract a release archive that must contain exactly one regular file,
 * <binaryName>, at its root. Refusing archives with extra entries or
 * directories prevents an unexpected payload from being written.
 */
async function extractArchive(archivePath, destination, binaryName) {
  const { entries, details } = await listArchive(archivePath);
  if (
    entries.length !== 1 ||
    entries[0] !== binaryName ||
    details.length !== 1 ||
    !details[0].startsWith("-")
  ) {
    throw new Error(`Release archive must contain only ${binaryName} at its root.`);
  }

  await fs.mkdir(destination, { recursive: true });
  try {
    await execFileAsync(tarCommand(), ["-xzf", archivePath, "-C", destination], tarOptions);
  } catch (error) {
    throw new Error(`Unable to extract the release archive: ${error.message}`);
  }

  const binaryPath = path.join(destination, binaryName);
  if (process.platform !== "win32") {
    await fs.chmod(binaryPath, 0o755);
  }
  const stat = await fs.lstat(binaryPath).catch(() => null);
  if (!stat || !stat.isFile() || stat.size === 0 || stat.size > MAX_ARCHIVE_BYTES) {
    throw new Error(`Extracted binary ${binaryName} is missing, not a regular file, empty, or oversized.`);
  }
  return binaryPath;
}

/** Create a single-file gzip tarball; used by tests and release helpers. */
async function createArchive(sourceDirectory, archivePath, binaryName) {
  await fs.mkdir(path.dirname(archivePath), { recursive: true });
  try {
    await execFileAsync(
      tarCommand(),
      ["-czf", archivePath, "-C", sourceDirectory, binaryName],
      tarOptions
    );
  } catch (error) {
    throw new Error(`Unable to create ${archivePath}: ${error.message}`);
  }
  return archivePath;
}

module.exports = { createArchive, extractArchive, listArchive, tarCommand };