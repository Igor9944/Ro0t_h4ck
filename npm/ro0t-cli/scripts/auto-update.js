"use strict";

const crypto = require("node:crypto");
const { execFile } = require("node:child_process");
const fs = require("node:fs/promises");
const os = require("node:os");
const path = require("node:path");
const { promisify } = require("node:util");
const { resolvePlatform } = require("./resolve-platform");
const { extractArchive, tarCommand } = require("./archive");
const {
  MAX_ARCHIVE_BYTES,
  RELEASES_URL,
  getReleaseAsset,
  readResponse,
  readVersionMarker,
  replaceBinary,
  writeVersionMarker
} = require("./install");
const { verifyBinary, verifySha256 } = require("./verify-binary");

const execFileAsync = promisify(execFile);

const DEFAULT_REGISTRY_URL = "https://registry.npmjs.org";
const PACKAGE_NAME = "ro0t-cli";
const CHECK_TIMEOUT_MS = 2500;
const DOWNLOAD_TIMEOUT_MS = 30000;
const MAX_METADATA_BYTES = 1024 * 1024;
const MAX_TARBALL_BYTES = 10 * 1024 * 1024;
const SKIP_ARGS = new Set(["--help", "-h", "--version", "-V"]);

function parseVersion(version) {
  const match = /^(\d+)\.(\d+)\.(\d+)(?:-([0-9A-Za-z.-]+))?(?:\+[0-9A-Za-z.-]+)?$/.exec(String(version));
  if (!match) {
    return null;
  }
  if (match[4] !== undefined && match[4].split(".").some((identifier) => identifier.length === 0)) {
    return null;
  }
  return {
    major: Number(match[1]),
    minor: Number(match[2]),
    patch: Number(match[3]),
    pre: match[4] === undefined ? null : match[4].split(".")
  };
}

function compareIdentifiers(a, b) {
  const aNumeric = /^\d+$/.test(a);
  const bNumeric = /^\d+$/.test(b);
  if (aNumeric && bNumeric) {
    const left = Number(a);
    const right = Number(b);
    return left === right ? 0 : left < right ? -1 : 1;
  }
  if (aNumeric) {
    return -1;
  }
  if (bNumeric) {
    return 1;
  }
  if (a < b) {
    return -1;
  }
  if (a > b) {
    return 1;
  }
  return 0;
}

/** SemVer precedence; returns NaN when either version is invalid. */
function compareVersions(a, b) {
  const left = parseVersion(a);
  const right = parseVersion(b);
  if (!left || !right) {
    return NaN;
  }
  for (const field of ["major", "minor", "patch"]) {
    if (left[field] !== right[field]) {
      return left[field] < right[field] ? -1 : 1;
    }
  }
  if (left.pre === null && right.pre === null) {
    return 0;
  }
  if (left.pre === null) {
    return 1;
  }
  if (right.pre === null) {
    return -1;
  }
  const length = Math.max(left.pre.length, right.pre.length);
  for (let index = 0; index < length; index += 1) {
    if (index >= left.pre.length) {
      return -1;
    }
    if (index >= right.pre.length) {
      return 1;
    }
    const ordering = compareIdentifiers(left.pre[index], right.pre[index]);
    if (ordering !== 0) {
      return ordering;
    }
  }
  return 0;
}

function envFlagEnabled(value) {
  if (value === undefined || value === null) {
    return false;
  }
  return !["", "0", "false", "no", "off", "non"].includes(String(value).trim().toLowerCase());
}

function parseBoolean(value) {
  const normalized = String(value).trim().toLowerCase();
  if (["true", "1", "oui", "yes"].includes(normalized)) {
    return true;
  }
  if (["false", "0", "non", "no"].includes(normalized)) {
    return false;
  }
  return undefined;
}

function defaultConfigPath(env = process.env, platform = process.platform) {
  if (env.RO0T_CLI_CONFIG_PATH) {
    return env.RO0T_CLI_CONFIG_PATH;
  }
  if (platform === "win32") {
    const base = env.LOCALAPPDATA || env.APPDATA;
    if (base) {
      return path.join(base, "Ro0t_CLI", "config.toml");
    }
  } else if (platform === "darwin") {
    if (env.HOME) {
      return path.join(env.HOME, "Library", "Application Support", "Ro0t_CLI", "config.toml");
    }
  } else {
    if (env.XDG_DATA_HOME && path.isAbsolute(env.XDG_DATA_HOME)) {
      return path.join(env.XDG_DATA_HOME, "Ro0t_CLI", "config.toml");
    }
    if (env.HOME) {
      return path.join(env.HOME, ".local", "share", "Ro0t_CLI", "config.toml");
    }
  }
  return path.join(process.cwd(), "Ro0t_CLI", "config.toml");
}

/** Read `auto_update` from the Rust config file; returns undefined when absent. */
async function readConfigAutoUpdate(configPath) {
  let content;
  try {
    content = await fs.readFile(configPath, "utf8");
  } catch {
    return undefined;
  }
  let section = null;
  let value;
  for (const rawLine of content.split(/\r?\n/)) {
    const line = rawLine.replace(/#.*$/, "").trim();
    if (line === "") {
      continue;
    }
    if (line.startsWith("[") && line.endsWith("]")) {
      section = line.slice(1, -1).trim();
      continue;
    }
    const separator = line.indexOf("=");
    if (separator === -1) {
      continue;
    }
    const key = line.slice(0, separator).trim();
    const rawValue = line.slice(separator + 1).trim().replace(/^["']|["']$/g, "");
    if (key === "auto_update" && (section === null || section === "scan" || section === "update")) {
      const parsed = parseBoolean(rawValue);
      if (parsed !== undefined) {
        value = parsed;
      }
    }
  }
  return value;
}

function parseIntegrity(integrity) {
  if (typeof integrity !== "string") {
    return null;
  }
  const token = integrity.split(/\s+/).find((entry) => entry.startsWith("sha512-"));
  if (!token) {
    return null;
  }
  const digest = token.slice("sha512-".length);
  return /^[A-Za-z0-9+/=]+$/.test(digest) ? digest : null;
}

function verifyIntegrity(data, expectedDigest) {
  const actual = crypto.createHash("sha512").update(data).digest("base64");
  if (actual !== expectedDigest) {
    throw new Error(`npm tarball integrity mismatch: expected sha512-${expectedDigest}, got sha512-${actual}.`);
  }
}

async function extractManifestFromNpmTarball(tarballPath, destination) {
  try {
    await execFileAsync(
      tarCommand(),
      ["-xzf", tarballPath, "-C", destination, "package/release-manifest.json"],
      { encoding: "utf8", maxBuffer: MAX_METADATA_BYTES, timeout: DOWNLOAD_TIMEOUT_MS, windowsHide: true }
    );
  } catch (error) {
    throw new Error(`Unable to read package/release-manifest.json from the npm tarball: ${error.message}`);
  }
  const manifestPath = path.join(destination, "package", "release-manifest.json");
  const stat = await fs.lstat(manifestPath).catch(() => null);
  if (!stat || !stat.isFile() || stat.size === 0 || stat.size > MAX_METADATA_BYTES) {
    throw new Error("The npm tarball does not contain a valid package/release-manifest.json file.");
  }
  try {
    return JSON.parse(await fs.readFile(manifestPath, "utf8"));
  } catch (error) {
    throw new Error(`Release manifest in the npm tarball is not valid JSON: ${error.message}`);
  }
}

async function getInstalledVersion(packageRoot, target, packageJson) {
  const vendorDirectory = path.join(packageRoot, "vendor", target.id);
  const marker = await readVersionMarker(vendorDirectory);
  if (marker) {
    return marker;
  }
  if (packageJson && parseVersion(packageJson.version)) {
    return packageJson.version;
  }
  throw new Error("Unable to determine the installed ro0t version.");
}

function resolveCheckTimeout(options, env) {
  const configured = Number(options.checkTimeoutMs ?? env.RO0T_UPDATE_TIMEOUT_MS);
  if (Number.isFinite(configured) && configured > 0) {
    return configured;
  }
  return CHECK_TIMEOUT_MS;
}

/**
 * Check npm for a newer ro0t-cli release and, when one exists, install the
 * matching verified binary over the currently installed one. Never throws:
 * offline or failed updates leave the existing binary untouched.
 */
async function maybeAutoUpdate(options = {}) {
  const packageRoot = options.packageRoot || path.resolve(__dirname, "..");
  const env = options.env || process.env;
  const args = options.args || [];
  const platform = options.platform || env.RO0T_TEST_PLATFORM || process.platform;
  const arch = options.arch || env.RO0T_TEST_ARCH || process.arch;
  const log = options.log || ((message) => process.stderr.write(`${message}\n`));
  const debug = envFlagEnabled(env.RO0T_DEBUG_UPDATE);

  if (options.disabled || envFlagEnabled(env.RO0T_NO_AUTO_UPDATE)) {
    return { status: "disabled", updated: false };
  }
  if (args.some((arg) => SKIP_ARGS.has(arg))) {
    return { status: "skipped", reason: "help-or-version", updated: false };
  }
  const configPath = options.configPath || defaultConfigPath(env, process.platform);
  if ((await readConfigAutoUpdate(configPath)) === false) {
    return { status: "disabled", reason: "config", updated: false };
  }

  let target;
  let current;
  try {
    target = resolvePlatform(platform, arch);
    let packageJson = null;
    try {
      packageJson = JSON.parse(await fs.readFile(path.join(packageRoot, "package.json"), "utf8"));
    } catch {
      packageJson = null;
    }
    current = await getInstalledVersion(packageRoot, target, packageJson);
  } catch (error) {
    if (debug) {
      log(`ro0t: vérification de mise à jour ignorée (${error.message}).`);
    }
    return { status: "error", phase: "setup", updated: false, error };
  }

  const registryUrl = (options.registryUrl || env.RO0T_REGISTRY_URL || DEFAULT_REGISTRY_URL).replace(/\/+$/, "");
  const checkTimeoutMs = resolveCheckTimeout(options, env);
  let metadata;
  let latest;
  try {
    const metadataBytes = await readResponse(
      `${registryUrl}/${PACKAGE_NAME}/latest`,
      "npm registry metadata",
      MAX_METADATA_BYTES,
      checkTimeoutMs,
      "ro0t-cli-launcher"
    );
    metadata = JSON.parse(metadataBytes.toString("utf8"));
    latest = metadata && metadata.version;
    if (!parseVersion(latest)) {
      throw new Error("npm registry metadata has no valid version.");
    }
  } catch (error) {
    if (debug) {
      log(`ro0t: vérification de mise à jour ignorée (${error.message}).`);
    }
    return { status: "error", phase: "check", updated: false, current, error };
  }

  if (compareVersions(latest, current) <= 0) {
    return { status: "up-to-date", updated: false, current, latest };
  }

  try {
    const dist = metadata.dist || {};
    const tarballUrl = typeof dist.tarball === "string" && /^https?:\/\//i.test(dist.tarball) ? dist.tarball : null;
    if (!tarballUrl) {
      throw new Error("npm registry metadata has no tarball URL.");
    }
    const integrityDigest = parseIntegrity(dist.integrity);
    if (!integrityDigest) {
      throw new Error("npm registry metadata has no sha512 integrity digest.");
    }

    const temporaryDirectory = await fs.mkdtemp(path.join(os.tmpdir(), "ro0t-cli-update-"));
    try {
      const tarballBytes = await readResponse(
        tarballUrl,
        `${PACKAGE_NAME}@${latest} npm tarball`,
        MAX_TARBALL_BYTES,
        options.downloadTimeoutMs || DOWNLOAD_TIMEOUT_MS,
        "ro0t-cli-launcher"
      );
      verifyIntegrity(tarballBytes, integrityDigest);

      const tarballPath = path.join(temporaryDirectory, `${PACKAGE_NAME}-${latest}.tgz`);
      await fs.writeFile(tarballPath, tarballBytes, { flag: "wx" });
      const manifestDirectory = path.join(temporaryDirectory, "manifest");
      await fs.mkdir(manifestDirectory);
      const manifest = await extractManifestFromNpmTarball(tarballPath, manifestDirectory);
      const asset = getReleaseAsset(manifest, latest, target);

      const releasesUrl = (options.releasesUrl || env.RO0T_RELEASES_URL || RELEASES_URL).replace(/\/+$/, "");
      const archiveBytes = await readResponse(
        `${releasesUrl}/v${latest}/${asset.file}`,
        `release archive ${asset.file}`,
        MAX_ARCHIVE_BYTES,
        options.downloadTimeoutMs || DOWNLOAD_TIMEOUT_MS,
        "ro0t-cli-launcher"
      );
      verifySha256(archiveBytes, asset.sha256);

      const archivePath = path.join(temporaryDirectory, asset.file);
      await fs.writeFile(archivePath, archiveBytes, { flag: "wx" });
      const extractedBinary = await extractArchive(
        archivePath,
        path.join(temporaryDirectory, "extracted"),
        target.binary
      );
      await verifyBinary(extractedBinary, latest);

      const vendorDirectory = path.join(packageRoot, "vendor", target.id);
      await fs.mkdir(vendorDirectory, { recursive: true });
      const binaryPath = path.join(vendorDirectory, target.binary);
      await replaceBinary(extractedBinary, binaryPath);
      await verifyBinary(binaryPath, latest);
      await writeVersionMarker(vendorDirectory, latest);

      log(`ro0t: mise à jour automatique ${current} → ${latest} installée.`);
      return { status: "updated", updated: true, from: current, to: latest, binaryPath };
    } finally {
      await fs.rm(temporaryDirectory, { recursive: true, force: true });
    }
  } catch (error) {
    log(`ro0t: mise à jour automatique vers ${latest} impossible (${error.message}). Version ${current} conservée.`);
    return { status: "error", phase: "update", updated: false, from: current, to: latest, error };
  }
}

module.exports = {
  DEFAULT_REGISTRY_URL,
  compareVersions,
  defaultConfigPath,
  getInstalledVersion,
  maybeAutoUpdate,
  parseIntegrity,
  readConfigAutoUpdate,
  verifyIntegrity
};
