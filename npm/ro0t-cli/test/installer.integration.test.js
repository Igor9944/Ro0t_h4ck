"use strict";

const assert = require("node:assert/strict");
const { createHash } = require("node:crypto");
const { execFileSync } = require("node:child_process");
const fs = require("node:fs/promises");
const http = require("node:http");
const os = require("node:os");
const path = require("node:path");
const { test } = require("node:test");
const { install } = require("../scripts/install");
const { resolvePlatform } = require("../scripts/resolve-platform");

const nativeBinary = process.env.RO0T_TEST_BINARY;

test("downloads, verifies, extracts, and executes the native release binary", {
  skip: !nativeBinary
}, async () => {
  const platform = process.env.RO0T_TEST_PLATFORM;
  const arch = process.env.RO0T_TEST_ARCH;
  assert.ok(platform);
  assert.ok(arch);

  const target = resolvePlatform(platform, arch);
  const targetId = target.id;
  const executableName = target.binary;
  const archiveName = `ro0t-v0.1.0-${target.id}.tar.gz`;
  const temporaryDirectory = await fs.mkdtemp(path.join(os.tmpdir(), "ro0t-cli-installer-test-"));
  const packageRoot = path.join(temporaryDirectory, "package");
  const archiveDirectory = path.join(temporaryDirectory, "archive");
  const archivePath = path.join(temporaryDirectory, archiveName);
  await fs.mkdir(packageRoot);
  await fs.mkdir(archiveDirectory);
  await fs.copyFile(path.resolve(nativeBinary), path.join(archiveDirectory, executableName));
  execFileSync("tar", ["-czf", archivePath, "-C", archiveDirectory, executableName]);

  const archive = await fs.readFile(archivePath);
  const manifest = {
    schemaVersion: 1,
    version: "0.1.0",
    assets: [{
      platform: targetId,
      file: archiveName,
      binary: executableName,
      sha256: createHash("sha256").update(archive).digest("hex")
    }]
  };
  await fs.writeFile(
    path.join(packageRoot, "package.json"),
    JSON.stringify({ version: manifest.version })
  );
  await fs.writeFile(
    path.join(packageRoot, "release-manifest.json"),
    JSON.stringify(manifest)
  );

  const server = http.createServer((request, response) => {
    if (request.url === `/releases/v0.1.0/${archiveName}`) {
      response.writeHead(200, { "content-length": archive.length }).end(archive);
    } else {
      response.writeHead(404).end();
    }
  });

  try {
    await new Promise((resolve, reject) => {
      server.once("error", reject);
      server.listen(0, "127.0.0.1", resolve);
    });
    const address = server.address();
    const installOptions = {
      packageRoot,
      platform,
      arch,
      releasesUrl: `http://127.0.0.1:${address.port}/releases`
    };
    manifest.assets[0].sha256 = "0".repeat(64);
    await fs.writeFile(path.join(packageRoot, "release-manifest.json"), JSON.stringify(manifest));
    await assert.rejects(install(installOptions), /SHA-256 mismatch/);
    manifest.assets[0].sha256 = createHash("sha256").update(archive).digest("hex");
    await fs.writeFile(path.join(packageRoot, "release-manifest.json"), JSON.stringify(manifest));
    const installed = await install(installOptions);
    assert.equal(installed.platform, targetId);
    assert.equal(installed.version, "0.1.0");
    assert.equal(path.basename(installed.binaryPath), executableName);
    assert.equal(await fs.readFile(installed.binaryPath).then((bytes) => bytes.length > 0), true);
  } finally {
    await new Promise((resolve, reject) => {
      server.close((error) => error ? reject(error) : resolve());
    });
    await fs.rm(temporaryDirectory, { recursive: true, force: true });
  }
});
