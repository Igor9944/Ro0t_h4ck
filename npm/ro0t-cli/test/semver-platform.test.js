"use strict";

const assert = require("node:assert/strict");
const cp = require("node:child_process");
const fs = require("node:fs/promises");
const os = require("node:os");
const crypto = require("node:crypto");
const path = require("node:path");
const { test } = require("node:test");

const { resolvePlatform } = require("../scripts/resolve-platform");
const { install } = require("../scripts/install");
const { verifyRelease } = require("../scripts/verify-release");

const packageRoot = path.resolve(__dirname, "..");

/* ------------------------------------------------------------------ */
/* Minimal SemVer subset used by the publish workflow.                */
/* Mirrors: npm install semver ...  semver.compare() / semver.prerelease() */
/* ------------------------------------------------------------------ */

function parse(version) {
  const match = /^(\d+)\.(\d+)\.(\d+)(?:-([0-9A-Za-z.-]+))?$/.exec(String(version));
  if (!match) return null;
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
  if (aNumeric && bNumeric) return Number(a) - Number(b);
  if (aNumeric) return -1;
  if (bNumeric) return 1;
  if (a < b) return -1;
  if (a > b) return 1;
  return 0;
}

function compare(a, b) {
  const pa = parse(a);
  const pb = parse(b);
  if (!pa || !pb) return NaN;
  for (const field of ["major", "minor", "patch"]) {
    if (pa[field] !== pb[field]) return pa[field] < pb[field] ? -1 : 1;
  }
  if (pa.pre === null && pb.pre === null) return 0;
  if (pa.pre === null) return 1;
  if (pb.pre === null) return -1;
  const length = Math.max(pa.pre.length, pb.pre.length);
  for (let i = 0; i < length; i++) {
    if (i >= pa.pre.length) return -1;
    if (i >= pb.pre.length) return 1;
    const ordering = compareIdentifiers(pa.pre[i], pb.pre[i]);
    if (ordering !== 0) return ordering;
  }
  return 0;
}

function prerelease(version) {
  const parsed = parse(version);
  return parsed === null ? null : (parsed.pre === null ? null : parsed.pre.join("."));
}

function distTag(version) {
  const parsed = parse(version);
  if (!parsed) throw new Error(`Invalid SemVer version: ${version}`);
  return parsed.pre === null ? "latest" : "next";
}

function publishAllowed(requested, latest) {
  if (!parse(requested)) return false;
  if (latest === undefined || latest === null || latest === "") return true;
  return compare(requested, latest) >= 0;
}

test("semver compares stable releases in order", () => {
  assert.equal(compare("1.0.0", "2.0.0"), -1);
  assert.equal(compare("2.0.0", "1.0.0"), 1);
  assert.equal(compare("1.0.0", "1.0.0"), 0);
  assert.equal(compare("1.2.3", "1.2.4"), -1);
  assert.equal(compare("1.2.4", "1.2.3"), 1);
  assert.equal(compare("1.0.0", "1.0.1"), -1);
  assert.equal(compare("10.0.0", "2.0.0"), 1);
});

test("semver orders prereleases below their release", () => {
  assert.equal(compare("1.0.0-alpha", "1.0.0"), -1);
  assert.equal(compare("1.0.0", "1.0.0-alpha"), 1);
  assert.equal(compare("1.0.0-rc.1", "1.0.0"), -1);
  assert.equal(compare("1.0.0-beta", "1.0.0-rc.1"), -1);
  assert.equal(compare("1.0.0-rc.1", "1.0.0-beta"), 1);
  assert.equal(compare("1.0.0-alpha", "1.0.0-alpha.1"), -1);
  assert.equal(compare("1.0.0-alpha.1", "1.0.0-alpha"), 1);
  assert.equal(compare("1.0.0-1", "1.0.0-alpha"), -1);
});

test("semver detects equality of stable and prerelease versions", () => {
  assert.equal(compare("0.1.4", "0.1.4"), 0);
  assert.equal(compare("0.1.4-rc.1", "0.1.4-rc.1"), 0);
  assert.equal(compare("0.1.4-rc.1", "0.1.4-rc.2"), -1);
  assert.equal(compare("0.1.4-rc.2", "0.1.4-rc.1"), 1);
});

test("semver reports lower and higher versions", () => {
  assert.ok(compare("0.1.3", "0.1.4") < 0);
  assert.ok(compare("0.1.5", "0.1.4") > 0);
  assert.ok(compare("0.1.4-rc.1", "0.1.4") < 0);
  assert.ok(compare("0.1.4", "0.1.4-rc.1") > 0);
});

test("semver rejects invalid versions", () => {
  assert.equal(compare("invalid", "1.0.0"), NaN);
  assert.equal(compare("1.0.0", "invalid"), NaN);
  assert.equal(compare("", "1.0.0"), NaN);
  assert.equal(compare("1.0", "1.0.0"), NaN);
  assert.equal(compare("v1.0.0", "1.0.0"), NaN);
  assert.equal(compare("1.0.0-", "1.0.0"), NaN);
  assert.equal(prerelease("invalid"), null);
  assert.equal(prerelease("1.0.0"), null);
  assert.equal(prerelease("1.0.0-rc.1"), "rc.1");
  assert.equal(prerelease("1.0.0-alpha.2"), "alpha.2");
});

test("dist-tag is next for prereleases and latest for stable releases", () => {
  assert.equal(distTag("0.1.4"), "latest");
  assert.equal(distTag("0.1.4-rc.1"), "next");
  assert.equal(distTag("0.1.4-alpha"), "next");
  assert.equal(distTag("1.0.0"), "latest");
  assert.throws(() => distTag("not-a-version"), /Invalid SemVer/);
});

test("publish is allowed when nothing is on npm, blocked below it, allowed at or above it", () => {
  assert.equal(publishAllowed("0.1.4", undefined), true);
  assert.equal(publishAllowed("0.1.4", ""), true);
  assert.equal(publishAllowed("0.1.4", "0.1.3"), true);
  assert.equal(publishAllowed("0.1.4", "0.1.4"), true);
  assert.equal(publishAllowed("0.1.4", "0.1.5"), false);
  assert.equal(publishAllowed("0.1.4-rc.1", "0.1.3"), true);
  assert.equal(publishAllowed("not-a-version", "0.1.3"), false);
});

/* ------------------------------------------------------------------ */
/* Platform resolution and macOS refusal                              */
/* ------------------------------------------------------------------ */

test("resolves the four distributed platforms", () => {
  assert.equal(resolvePlatform("win32", "x64").id, "windows-x64");
  assert.equal(resolvePlatform("win32", "x64").binary, "ro0t.exe");
  assert.equal(resolvePlatform("win32", "arm64").id, "windows-arm64");
  assert.equal(resolvePlatform("win32", "arm64").binary, "ro0t.exe");
  assert.equal(resolvePlatform("linux", "x64").id, "linux-x64");
  assert.equal(resolvePlatform("linux", "x64").binary, "ro0t");
  assert.equal(resolvePlatform("linux", "arm64").id, "linux-arm64");
  assert.equal(resolvePlatform("linux", "arm64").binary, "ro0t");
});

test("rejects unknown platforms and architectures", () => {
  assert.throws(() => resolvePlatform("freebsd", "x64"), /Unsupported platform or architecture/);
  assert.throws(() => resolvePlatform("linux", "ia32"), /Unsupported platform or architecture/);
  assert.throws(() => resolvePlatform("macos", "x64"), /Unsupported platform or architecture/);
  assert.throws(() => resolvePlatform("macos", "arm64"), /Unsupported platform or architecture/);
});

test("refuses macOS x64 before any download", async () => {
  const directory = await fs.mkdtemp(path.join(os.tmpdir(), "ro0t-cli-test-"));
  try {
    await fs.mkdir(path.join(directory, "package"));
    await fs.writeFile(path.join(directory, "package", "package.json"), JSON.stringify({ version: "0.1.4" }));

    await assert.rejects(
      install({
        packageRoot: path.join(directory, "package"),
        platform: "darwin",
        arch: "x64",
        releasesUrl: "http://127.0.0.1:1/releases"
      }),
      /not yet distributed/
    );
  } finally {
    await fs.rm(directory, { recursive: true, force: true });
  }
});

test("refuses macOS ARM64 before any download", async () => {
  const directory = await fs.mkdtemp(path.join(os.tmpdir(), "ro0t-cli-test-"));
  try {
    await fs.mkdir(path.join(directory, "package"));
    await fs.writeFile(path.join(directory, "package", "package.json"), JSON.stringify({ version: "0.1.4" }));

    await assert.rejects(
      install({
        packageRoot: path.join(directory, "package"),
        platform: "darwin",
        arch: "arm64",
        releasesUrl: "http://127.0.0.1:1/releases"
      }),
      /not yet distributed/
    );
  } finally {
    await fs.rm(directory, { recursive: true, force: true });
  }
});

test("rejects unsupported platforms before downloading", async () => {
  const directory = await fs.mkdtemp(path.join(os.tmpdir(), "ro0t-cli-test-"));
  try {
    await fs.mkdir(path.join(directory, "package"));
    await fs.writeFile(path.join(directory, "package", "package.json"), JSON.stringify({ version: "0.1.4" }));

    await assert.rejects(
      install({
        packageRoot: path.join(directory, "package"),
        platform: "freebsd",
        arch: "x64",
        releasesUrl: "http://127.0.0.1:1/releases"
      }),
      /Unsupported platform or architecture/
    );
  } finally {
    await fs.rm(directory, { recursive: true, force: true });
  }
});

test("release manifest must contain exactly the four distributed platforms", async () => {
  const directory = await fs.mkdtemp(path.join(os.tmpdir(), "ro0t-cli-test-"));
  try {
    const asset = (platform, binary, sha) => ({
      platform,
      file: `ro0t-v0.1.0-${platform}.tar.gz`,
      binary,
      sha256: sha
    });
    const base = [asset("windows-x64", "ro0t.exe", "a".repeat(64)), asset("windows-arm64", "ro0t.exe", "b".repeat(64)), asset("linux-x64", "ro0t", "c".repeat(64))];

    await fs.writeFile(path.join(directory, "release-manifest.json"), JSON.stringify({ schemaVersion: 1, version: "0.1.0", assets: base }));
    assert.throws(() => verifyRelease(directory, "0.1.0"), /exactly the four supported native targets/);

    const withMacos = [asset("macos-x64", "ro0t", "d".repeat(64))].concat(base);
    await fs.writeFile(path.join(directory, "release-manifest.json"), JSON.stringify({ schemaVersion: 1, version: "0.1.0", assets: withMacos }));
    assert.throws(() => verifyRelease(directory, "0.1.0"), /unknown or duplicate platform/);

    const dummyDigest = crypto.createHash("sha256").update(Buffer.from("x")).digest("hex");
    const allFour = [
      asset("windows-x64", "ro0t.exe", dummyDigest),
      asset("windows-arm64", "ro0t.exe", dummyDigest),
      asset("linux-x64", "ro0t", dummyDigest),
      asset("linux-arm64", "ro0t", dummyDigest)
    ];
    await fs.writeFile(path.join(directory, "release-manifest.json"), JSON.stringify({ schemaVersion: 1, version: "0.1.0", assets: allFour }));
    await fs.writeFile(path.join(directory, "ro0t-v0.1.0-windows-x64.tar.gz"), Buffer.from("x"));
    await fs.writeFile(path.join(directory, "ro0t-v0.1.0-windows-arm64.tar.gz"), Buffer.from("x"));
    await fs.writeFile(path.join(directory, "ro0t-v0.1.0-linux-x64.tar.gz"), Buffer.from("x"));
    await fs.writeFile(path.join(directory, "ro0t-v0.1.0-linux-arm64.tar.gz"), Buffer.from("x"));
    assert.equal(verifyRelease(directory, "0.1.0").assets.length, 4);
  } finally {
    await fs.rm(directory, { recursive: true, force: true });
  }
});

/* ------------------------------------------------------------------ */
/* release-manifest.json must ship inside the npm tarball             */
/* ------------------------------------------------------------------ */

test("package.json files list pins release-manifest.json", async () => {
  const packageJson = JSON.parse(await fs.readFile(path.join(packageRoot, "package.json"), "utf8"));
  assert.ok(packageJson.files.includes("release-manifest.json"), "files list must include release-manifest.json");
});

test("npm tarball contains package/release-manifest.json", async () => {
  const packageJson = JSON.parse(await fs.readFile(path.join(packageRoot, "package.json"), "utf8"));
  const manifestPath = path.join(packageRoot, "release-manifest.json");
  const tarball = path.join(packageRoot, `ro0t-cli-${packageJson.version}.tgz`);
  const originalManifest = await fs.readFile(manifestPath, "utf8").catch((error) => {
    if (error.code === "ENOENT") return null;
    throw error;
  });
  await fs.writeFile(manifestPath, JSON.stringify({ schemaVersion: 1, version: "0.1.0", assets: [] }));
  try {
    cp.execSync("npm pack", { cwd: packageRoot, encoding: "utf8", stdio: ["ignore", "pipe", "ignore"] });
    const listing = cp.execSync(`tar -tzf "${path.basename(tarball)}"`, { cwd: packageRoot, encoding: "utf8" });
    assert.ok(listing.includes("package/release-manifest.json"), "tarball must contain package/release-manifest.json");
  } finally {
    if (originalManifest === null) {
      await fs.rm(manifestPath, { force: true }).catch(() => {});
    } else {
      await fs.writeFile(manifestPath, originalManifest);
    }
    await fs.rm(tarball, { force: true }).catch(() => {});
  }
});
