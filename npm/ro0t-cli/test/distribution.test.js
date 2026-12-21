"use strict";

const assert = require("node:assert/strict");
const { createHash } = require("node:crypto");
const { EventEmitter } = require("node:events");
const fs = require("node:fs/promises");
const os = require("node:os");
const path = require("node:path");
const { after, test } = require("node:test");
const { getBinaryPath, main } = require("../bin/ro0t");
const { resolvePlatform } = require("../scripts/resolve-platform");
const { createArchive } = require("../scripts/archive");
const { extractArchive, getReleaseAsset, install } = require("../scripts/install");
const { verifySha256 } = require("../scripts/verify-binary");
const { verifyRelease } = require("../scripts/verify-release");

const temporaryDirectories = [];

async function temporaryDirectory() {
  const directory = await fs.mkdtemp(path.join(os.tmpdir(), "ro0t-cli-test-"));
  temporaryDirectories.push(directory);
  return directory;
}

after(async () => {
  await Promise.all(temporaryDirectories.map((directory) => fs.rm(directory, { recursive: true, force: true })));
});

test("resolves all requested operating systems and architectures", () => {
  assert.equal(resolvePlatform("win32", "x64").id, "windows-x64");
  assert.equal(resolvePlatform("win32", "arm64").binary, "ro0t.exe");
  assert.equal(resolvePlatform("linux", "x64").id, "linux-x64");
  assert.equal(resolvePlatform("linux", "arm64").id, "linux-arm64");
  assert.equal(resolvePlatform("darwin", "x64").id, "macos-x64");
  assert.equal(resolvePlatform("darwin", "arm64").id, "macos-arm64");
});

test("launcher resolves native executable names for Windows and Unix", () => {
  const packageRoot = path.resolve("fixture-package");
  assert.equal(getBinaryPath(packageRoot, "win32", "arm64"), path.join(packageRoot, "vendor", "windows-arm64", "ro0t.exe"));
  assert.equal(getBinaryPath(packageRoot, "darwin", "x64"), path.join(packageRoot, "vendor", "macos-x64", "ro0t"));
});

test("rejects unknown operating systems and architectures", () => {
  assert.throws(() => resolvePlatform("freebsd", "x64"), /Unsupported platform or architecture/);
  assert.throws(() => resolvePlatform("linux", "ia32"), /Unsupported platform or architecture/);
});

test("verifies SHA-256 and rejects mismatched or malformed digests", () => {
  const data = Buffer.from("release bytes");
  const digest = verifySha256(data, "ff7a5e6429d2c8511521e4abf41cd54a3e525ef4a1f24f8d1c67ede9d17874dd");
  assert.equal(digest.length, 64);
  assert.throws(() => verifySha256(data, "0".repeat(64)), /SHA-256 mismatch/);
  assert.throws(() => verifySha256(data, "invalid"), /invalid SHA-256/);
});

test("accepts only matching release assets in a manifest", () => {
  const target = resolvePlatform("linux", "x64");
  const manifest = {
    schemaVersion: 1,
    version: "0.1.0",
    assets: [{
      platform: "linux-x64",
      file: "ro0t-v0.1.0-linux-x64.tar.gz",
      binary: "ro0t",
      sha256: "a".repeat(64)
    }]
  };
  assert.equal(getReleaseAsset(manifest, "0.1.0", target).platform, "linux-x64");
  assert.throws(() => getReleaseAsset(manifest, "0.2.0", target), /does not match/);
});

test("validates all release archives before pinning their manifest in npm", async () => {
  const directory = await temporaryDirectory();
  const platforms = [
    ["windows-x64", "ro0t.exe"],
    ["windows-arm64", "ro0t.exe"],
    ["linux-x64", "ro0t"],
    ["linux-arm64", "ro0t"],
    ["macos-x64", "ro0t"],
    ["macos-arm64", "ro0t"]
  ];
  const assets = [];
  for (const [platform, binary] of platforms) {
    const file = `ro0t-v0.1.0-${platform}.tar.gz`;
    const contents = Buffer.from(`archive:${platform}`);
    await fs.writeFile(path.join(directory, file), contents);
    assets.push({
      platform,
      file,
      binary,
      sha256: createHash("sha256").update(contents).digest("hex")
    });
  }
  await fs.writeFile(
    path.join(directory, "release-manifest.json"),
    JSON.stringify({ schemaVersion: 1, version: "0.1.0", assets })
  );

  assert.equal(verifyRelease(directory, "0.1.0").assets.length, 6);
  await fs.writeFile(path.join(directory, assets[0].file), "modified");
  assert.throws(() => verifyRelease(directory, "0.1.0"), /SHA-256 mismatch/);
});

test("extracts a single expected executable from a release archive", async () => {
  const directory = await temporaryDirectory();
  const source = path.join(directory, "source");
  const destination = path.join(directory, "destination");
  await fs.mkdir(source);
  await fs.writeFile(path.join(source, "ro0t"), "test executable");
  const archive = path.join(directory, "release.tar.gz");
  await createArchive(source, archive, "ro0t");

  const extracted = await extractArchive(archive, destination, "ro0t");
  assert.equal(await fs.readFile(extracted, "utf8"), "test executable");
  await assert.rejects(extractArchive(archive, destination, "other"), /must contain only/);
});

test("refuses to install without a pinned release manifest", async () => {
  const directory = await temporaryDirectory();
  const packageRoot = path.join(directory, "package");
  await fs.mkdir(packageRoot);
  await fs.writeFile(path.join(packageRoot, "package.json"), JSON.stringify({ version: "0.1.0" }));

  await assert.rejects(
    install({
      packageRoot,
      platform: "linux",
      arch: "x64",
      releasesUrl: "http://127.0.0.1:1/releases"
    }),
    /no pinned release manifest/
  );
});

test("rejects unsupported platforms before downloading", async () => {
  const directory = await temporaryDirectory();
  const packageRoot = path.join(directory, "package");
  await fs.mkdir(packageRoot);
  await fs.writeFile(path.join(packageRoot, "package.json"), JSON.stringify({ version: "0.1.0" }));
  await fs.writeFile(
    path.join(packageRoot, "release-manifest.json"),
    JSON.stringify({ schemaVersion: 1, version: "0.1.0", assets: [] })
  );

  await assert.rejects(
    install({
      packageRoot,
      platform: "freebsd",
      arch: "x64",
      releasesUrl: "http://127.0.0.1:1/releases"
    }),
    /Unsupported platform or architecture/
  );
});

test("launcher forwards help/version arguments and preserves the child exit code", async () => {
  let observed;
  const fakeSpawn = (binaryPath, args, options) => {
    observed = { binaryPath, args, options };
    const child = new EventEmitter();
    child.exitCode = null;
    child.signalCode = null;
    child.kill = () => {};
    process.nextTick(() => {
      child.exitCode = 23;
      child.emit("close", 23, null);
    });
    return child;
  };

  const directory = await temporaryDirectory();
  const binaryPath = path.join(directory, "ro0t");
  await fs.writeFile(binaryPath, "fixture");
  await fs.chmod(binaryPath, 0o755);
  const helpResult = await main(["--help"], { binaryPath, spawnProcess: fakeSpawn });
  assert.deepEqual(observed.args, ["--help"]);
  assert.equal(observed.options.stdio, "inherit");
  assert.deepEqual(helpResult, { code: 23, signal: null });

  const versionResult = await main(["--version"], { binaryPath, spawnProcess: fakeSpawn });
  assert.deepEqual(observed.args, ["--version"]);
  assert.deepEqual(versionResult, { code: 23, signal: null });
});

test("launcher reports a missing binary and forwards interruption signals", async () => {
  const directory = await temporaryDirectory();
  await assert.rejects(
    main([], { binaryPath: path.join(directory, "missing-ro0t.exe") }),
    /binary is missing/
  );

  const binaryPath = path.join(directory, "ro0t.exe");
  await fs.writeFile(binaryPath, "fixture");
  await fs.chmod(binaryPath, 0o755);
  const signalSource = new EventEmitter();
  let child;
  const fakeSpawn = () => {
    child = new EventEmitter();
    child.exitCode = null;
    child.signalCode = null;
    child.kill = (signal) => {
      child.signalCode = signal;
    };
    return child;
  };
  const resultPromise = main([], { binaryPath, spawnProcess: fakeSpawn, signalSource });
  signalSource.emit("SIGINT");
  assert.equal(child.signalCode, "SIGINT");
  child.emit("close", null, "SIGINT");
  assert.deepEqual(await resultPromise, { code: null, signal: "SIGINT" });
});
