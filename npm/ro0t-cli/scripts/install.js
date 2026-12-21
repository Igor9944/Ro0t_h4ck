"use strict";

const { execFile } = require("node:child_process");
const { createWriteStream } = require("node:fs");
const fs = require("node:fs/promises");
const os = require("node:os");
const path = require("node:path");
const { pipeline } = require("node:stream/promises");
const { promisify } = require("node:util");
const { resolvePlatform } = require("./resolve-platform");
const { verifyBinary, verifySha256 } = require("./verify-binary");

const execFileAsync = promisify(execFile);
const MAX_ARCHIVE_BYTES = 100 * 1024 * 1024;
const REQUEST_TIMEOUT_MS = 30000;
const RELEASES_URL = "https://github.com/Igor9944/Ro0t_h4ck/releases/download";

function validateVersion(version) {
  if (!/^\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?$/.test(version)) {
    throw new Error(`Invalid package version "${version}".`);
  }
}

async function readResponse(url, description, maxBytes = MAX_ARCHIVE_BYTES) {
  const controller = new AbortController();
  const timeout = setTimeout(() => controller.abort(), REQUEST_TIMEOUT_MS);
  try {
    let response;
    try {
      response = await fetch(url, {
        headers: { "user-agent": "ro0t-cli-installer" },
        redirect: "follow",
        signal: controller.signal
      });
    } catch (error) {
      throw new Error(`Unable to reach ${description}: ${error.message}`);
    }
    if (!response.ok) {
      if (response.status === 404) {
        throw new Error(`${description} was not found (HTTP 404). The release may not be published yet.`);
      }
      throw new Error(`${description} request failed with HTTP ${response.status}.`);
    }

    const contentLength = Number(response.headers.get("content-length"));
    if (Number.isFinite(contentLength) && contentLength > maxBytes) {
      throw new Error(`${description} exceeds the ${maxBytes}-byte download limit.`);
    }
    const chunks = [];
    let total = 0;
    if (!response.body) {
      throw new Error(`${description} response was empty.`);
    }
    try {
      for await (const chunk of response.body) {
        total += chunk.length;
        if (total > maxBytes) {
          controller.abort();
          throw new Error(`${description} exceeds the ${maxBytes}-byte download limit.`);
        }
        chunks.push(chunk);
      }
    } catch (error) {
      if (error.name === "AbortError") {
        throw new Error(`${description} download timed out or was interrupted.`);
      }
      throw error;
    }
    if (total === 0) {
      throw new Error(`${description} response was empty.`);
    }
    return Buffer.concat(chunks, total);
  } finally {
    clearTimeout(timeout);
  }
}

async function extractArchive(archivePath, destination, binaryName) {
  let stdout;
  let details;
  try {
    ({ stdout } = await execFileAsync("tar", ["-tzf", archivePath], {
      encoding: "utf8",
      maxBuffer: 1024 * 1024,
      timeout: REQUEST_TIMEOUT_MS,
      windowsHide: true
    }));
    ({ stdout: details } = await execFileAsync("tar", ["-tvzf", archivePath], {
      encoding: "utf8",
      maxBuffer: 1024 * 1024,
      timeout: REQUEST_TIMEOUT_MS,
      windowsHide: true
    }));
  } catch (error) {
    throw new Error(`Unable to inspect the release archive: ${error.message}`);
  }

  const entries = stdout.split(/\r?\n/).filter(Boolean);
  const entryDetails = details.split(/\r?\n/).filter(Boolean);
  if (
    entries.length !== 1 ||
    entries[0] !== binaryName ||
    entryDetails.length !== 1 ||
    !entryDetails[0].startsWith("-")
  ) {
    throw new Error(`Release archive must contain only ${binaryName} at its root.`);
  }

  await fs.mkdir(destination, { recursive: true });
  try {
    await execFileAsync("tar", ["-xzf", archivePath, "-C", destination], {
      encoding: "utf8",
      timeout: REQUEST_TIMEOUT_MS,
      windowsHide: true
    });
  } catch (error) {
    throw new Error(`Unable to extract the release archive: ${error.message}`);
  }

  const binaryPath = path.join(destination, binaryName);
  const stat = await fs.lstat(binaryPath).catch(() => null);
  if (!stat || !stat.isFile() || stat.size === 0 || stat.size > MAX_ARCHIVE_BYTES) {
    throw new Error(`Extracted binary ${binaryName} is missing, not a regular file, empty, or oversized.`);
  }
  return binaryPath;
}

function getReleaseAsset(manifest, version, target) {
  if (!manifest || manifest.schemaVersion !== 1 || manifest.version !== version || !Array.isArray(manifest.assets)) {
    throw new Error("Release manifest is invalid or does not match the installed package version.");
  }
  const matches = manifest.assets.filter((asset) => asset && asset.platform === target.id);
  if (matches.length !== 1) {
    throw new Error(`Release manifest must contain exactly one asset for ${target.id}.`);
  }

  const asset = matches[0];
  const expectedFile = `ro0t-v${version}-${target.id}.tar.gz`;
  if (asset.file !== expectedFile || asset.binary !== target.binary) {
    throw new Error(`Release manifest contains unexpected asset metadata for ${target.id}.`);
  }
  if (!/^[a-f0-9]{64}$/i.test(asset.sha256 || "")) {
    throw new Error(`Release manifest has no valid SHA-256 digest for ${target.id}.`);
  }
  return asset;
}

async function install(options = {}) {
  const packageRoot = options.packageRoot || path.resolve(__dirname, "..");
  const packageJson = JSON.parse(await fs.readFile(path.join(packageRoot, "package.json"), "utf8"));
  const version = packageJson.version;
  validateVersion(version);
  const target = resolvePlatform(options.platform, options.arch);
  const tag = `v${version}`;
  const releasesUrl = options.releasesUrl || RELEASES_URL;
  let manifestBytes;
  try {
    manifestBytes = await fs.readFile(path.join(packageRoot, "release-manifest.json"));
  } catch (error) {
    if (error.code === "ENOENT") {
      throw new Error("The npm package has no pinned release manifest; refusing to download an unverified binary.");
    }
    throw error;
  }
  let manifest;
  try {
    manifest = JSON.parse(manifestBytes.toString("utf8"));
  } catch (error) {
    throw new Error(`Release manifest is not valid JSON: ${error.message}`);
  }
  const asset = getReleaseAsset(manifest, version, target);
  const archiveUrl = `${releasesUrl}/${tag}/${asset.file}`;
  const archiveBytes = await readResponse(archiveUrl, `release archive ${asset.file}`);
  verifySha256(archiveBytes, asset.sha256);

  const temporaryDirectory = await fs.mkdtemp(path.join(os.tmpdir(), "ro0t-cli-"));
  try {
    const archivePath = path.join(temporaryDirectory, asset.file);
    await fs.writeFile(archivePath, archiveBytes, { flag: "wx" });
    const extractedDirectory = path.join(temporaryDirectory, "extracted");
    const extractedBinary = await extractArchive(archivePath, extractedDirectory, target.binary);
    await verifyBinary(extractedBinary, version);

    const vendorDirectory = path.join(packageRoot, "vendor", target.id);
    await fs.mkdir(vendorDirectory, { recursive: true });
    const binaryPath = path.join(vendorDirectory, target.binary);
    const stagedBinary = path.join(vendorDirectory, `.${target.binary}.${process.pid}.tmp`);
    await fs.copyFile(extractedBinary, stagedBinary);
    if (process.platform !== "win32") {
      await fs.chmod(stagedBinary, 0o755);
    }
    await fs.rm(binaryPath, { force: true });
    await fs.rename(stagedBinary, binaryPath);
    await verifyBinary(binaryPath, version);
    return { binaryPath, platform: target.id, version };
  } finally {
    await fs.rm(temporaryDirectory, { recursive: true, force: true });
  }
}

if (require.main === module) {
  install()
    .then(({ platform, version }) => {
      console.log(`ro0t ${version} installed for ${platform}.`);
    })
    .catch((error) => {
      console.error(`ro0t-cli installation failed: ${error.message}`);
      process.exitCode = 1;
    });
}

module.exports = { extractArchive, getReleaseAsset, install, readResponse, validateVersion };
