"use strict";

const fs = require("node:fs/promises");
const os = require("node:os");
const path = require("node:path");
const { resolvePlatform } = require("./resolve-platform");
const { verifyBinary, verifySha256 } = require("./verify-binary");
const { extractArchive } = require("./archive");

const MAX_ARCHIVE_BYTES = 100 * 1024 * 1024;
const REQUEST_TIMEOUT_MS = 30000;
const RELEASES_URL = "https://github.com/Igor9944/Ro0t_h4ck/releases/download";
const VERSION_MARKER = ".ro0t-version";

function validateVersion(version) {
  if (!/^\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?$/.test(version)) {
    throw new Error(`Invalid package version "${version}".`);
  }
}

async function readResponse(
  url,
  description,
  maxBytes = MAX_ARCHIVE_BYTES,
  timeoutMs = REQUEST_TIMEOUT_MS,
  userAgent = "ro0t-cli-installer"
) {
  const controller = new AbortController();
  const timeout = setTimeout(() => controller.abort(), timeoutMs);
  try {
    let response;
    try {
      response = await fetch(url, {
        headers: { "user-agent": userAgent },
        redirect: "follow",
        signal: controller.signal
      });
    } catch (error) {
      if (error.name === "AbortError") {
        throw new Error(`Unable to reach ${description}: timed out after ${timeoutMs} ms.`);
      }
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

/**
 * Install `sourcePath` as `destinationPath` without leaving a truncated binary
 * behind. On Windows the existing binary is first moved aside, then restored
 * if the replacement rename fails (for example because it is still running).
 */
async function replaceBinary(sourcePath, destinationPath, options = {}) {
  const platform = options.platform || process.platform;
  const directory = path.dirname(destinationPath);
  const baseName = path.basename(destinationPath);
  const stagedBinary = path.join(directory, `.${baseName}.${process.pid}.tmp`);
  const backupBinary = path.join(directory, `.${baseName}.${process.pid}.bak`);
  try {
    await fs.copyFile(sourcePath, stagedBinary);
    if (platform !== "win32") {
      await fs.chmod(stagedBinary, 0o755);
    }
    if (platform === "win32") {
      let existingMoved = false;
      try {
        await fs.rename(destinationPath, backupBinary);
        existingMoved = true;
      } catch (error) {
        if (error.code !== "ENOENT") {
          throw error;
        }
      }
      try {
        await fs.rename(stagedBinary, destinationPath);
      } catch (error) {
        if (existingMoved) {
          await fs.rename(backupBinary, destinationPath).catch(() => {});
        }
        throw error;
      }
      if (existingMoved) {
        await fs.rm(backupBinary, { force: true }).catch(() => {});
      }
    } else {
      await fs.rename(stagedBinary, destinationPath);
    }
  } catch (error) {
    await fs.rm(stagedBinary, { force: true }).catch(() => {});
    throw error;
  }
}

async function writeVersionMarker(vendorDirectory, version) {
  validateVersion(version);
  const markerPath = path.join(vendorDirectory, VERSION_MARKER);
  const stagedMarker = path.join(vendorDirectory, `.${VERSION_MARKER}.${process.pid}.tmp`);
  try {
    await fs.writeFile(stagedMarker, `${version}\n`, { flag: "w" });
    await fs.rename(stagedMarker, markerPath);
  } catch (error) {
    await fs.rm(stagedMarker, { force: true }).catch(() => {});
    throw error;
  }
}

async function readVersionMarker(vendorDirectory) {
  try {
    const content = await fs.readFile(path.join(vendorDirectory, VERSION_MARKER), "utf8");
    const version = content.trim();
    return /^\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?$/.test(version) ? version : null;
  } catch {
    return null;
  }
}

async function install(options = {}) {
  const packageRoot = options.packageRoot || path.resolve(__dirname, "..");
  const packageJson = JSON.parse(await fs.readFile(path.join(packageRoot, "package.json"), "utf8"));
  const version = packageJson.version;
  validateVersion(version);
  const target = resolvePlatform(options.platform, options.arch);
  if (target.id.startsWith("macos-")) {
    throw new Error(
      `Platform ${target.platform}/${target.arch} (macOS) is not yet distributed by Ro0t_CLI. ` +
        "Only windows-x64, windows-arm64, linux-x64, and linux-arm64 binaries are available in this release. " +
        "macOS support is planned for a future version."
    );
  }
  const tag = `v${version}`;
  const releasesUrl = (options.releasesUrl || process.env.RO0T_RELEASES_URL || RELEASES_URL).replace(/\/+$/, "");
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
    await replaceBinary(extractedBinary, binaryPath);
    await verifyBinary(binaryPath, version);
    await writeVersionMarker(vendorDirectory, version);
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
      if (error && (error.code === "EACCES" || error.code === "EPERM")) {
        console.error(
          "Hint: the global npm prefix may not be writable. Check `npm config get prefix` " +
            "and fix its permissions, or install for the current user with `npm install --prefix ~/.ro0t-global`."
        );
      }
      process.exitCode = 1;
    });
}

module.exports = {
  MAX_ARCHIVE_BYTES,
  RELEASES_URL,
  REQUEST_TIMEOUT_MS,
  VERSION_MARKER,
  extractArchive,
  getReleaseAsset,
  install,
  readResponse,
  readVersionMarker,
  replaceBinary,
  validateVersion,
  writeVersionMarker
};
