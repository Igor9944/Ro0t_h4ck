"use strict";

const assert = require("node:assert/strict");
const { createHash } = require("node:crypto");
const fs = require("node:fs/promises");
const http = require("node:http");
const os = require("node:os");
const path = require("node:path");
const { after, test } = require("node:test");
const { createArchive } = require("../scripts/archive");
const { install } = require("../scripts/install");
const { resolvePlatform } = require("../scripts/resolve-platform");

const packageJson = JSON.parse(
  require("fs").readFileSync(path.join(__dirname, "..", "package.json"), "utf8")
);
const nativeBinary = process.env.RO0T_TEST_BINARY;
const temporaryDirectories = [];

async function temporaryDirectory() {
  const directory = await fs.mkdtemp(path.join(os.tmpdir(), "ro0t-cli-installer-test-"));
  temporaryDirectories.push(directory);
  return directory;
}

async function createFixture({
  platform,
  arch,
  version = packageJson.version,
  binaryContents = "fixture-binary"
}) {
  const target = resolvePlatform(platform, arch);
  const directory = await temporaryDirectory();
  const packageRoot = path.join(directory, "package");
  const archiveDirectory = path.join(directory, "archive");
  const archiveName = `ro0t-v${version}-${target.id}.tar.gz`;
  const archivePath = path.join(directory, archiveName);
  await fs.mkdir(packageRoot);
  await fs.mkdir(archiveDirectory);
  await fs.writeFile(path.join(archiveDirectory, target.binary), binaryContents);
  await createArchive(archiveDirectory, archivePath, target.binary);

  const archive = await fs.readFile(archivePath);
  const manifest = {
    schemaVersion: 1,
    version,
    assets: [
      {
        platform: target.id,
        file: archiveName,
        binary: target.binary,
        sha256: createHash("sha256").update(archive).digest("hex")
      }
    ]
  };
  await fs.writeFile(path.join(packageRoot, "package.json"), JSON.stringify({ version }));
  await fs.writeFile(path.join(packageRoot, "release-manifest.json"), JSON.stringify(manifest));

  return { directory, packageRoot, target, archiveName, archivePath, archive, manifest };
}

async function withServer(handler, callback) {
  const server = http.createServer(handler);
  await new Promise((resolve, reject) => {
    server.once("error", reject);
    server.listen(0, "127.0.0.1", resolve);
  });
  try {
    await callback(server.address().port);
  } finally {
    await new Promise((resolve, reject) => {
      server.close((error) => (error ? reject(error) : resolve()));
    });
  }
}

const serveArchive = (archive, archiveName) => (request, response) => {
  if (request.url.endsWith(`/${archiveName}`)) {
    response.writeHead(200, { "content-length": archive.length }).end(archive);
  } else {
    response.writeHead(404).end();
  }
};

test("downloads, verifies, extracts, and executes the native release binary", {
  skip: !nativeBinary
}, async () => {
  const platform = process.env.RO0T_TEST_PLATFORM;
  const arch = process.env.RO0T_TEST_ARCH;
  assert.ok(platform);
  assert.ok(arch);

  const fixture = await createFixture({
    platform,
    arch,
    binaryContents: await fs.readFile(nativeBinary)
  });

  await withServer(serveArchive(fixture.archive, fixture.archiveName), async (port) => {
    const options = {
      packageRoot: fixture.packageRoot,
      platform,
      arch,
      releasesUrl: `http://127.0.0.1:${port}/releases`
    };

    fixture.manifest.assets[0].sha256 = "0".repeat(64);
    await fs.writeFile(path.join(fixture.packageRoot, "release-manifest.json"), JSON.stringify(fixture.manifest));
    await assert.rejects(install(options), /SHA-256 mismatch/);

    fixture.manifest.assets[0].sha256 = createHash("sha256").update(fixture.archive).digest("hex");
    await fs.writeFile(path.join(fixture.packageRoot, "release-manifest.json"), JSON.stringify(fixture.manifest));
    const installed = await install(options);
    assert.equal(installed.platform, fixture.target.id);
    assert.equal(installed.version, packageJson.version);
    assert.equal(path.basename(installed.binaryPath), fixture.target.binary);
    assert.equal(await fs.readFile(installed.binaryPath).then((bytes) => bytes.length > 0), true);
    const marker = await fs.readFile(
      path.join(fixture.packageRoot, "vendor", fixture.target.id, ".ro0t-version"),
      "utf8"
    );
    assert.equal(marker.trim(), packageJson.version);
  });
});

test("surfaces HTTP 404 for a missing release asset", async () => {
  const fixture = await createFixture({ platform: "linux", arch: "x64" });

  await withServer((request, response) => response.writeHead(404).end(), async (port) => {
    await assert.rejects(
      install({
        packageRoot: fixture.packageRoot,
        platform: "linux",
        arch: "x64",
        releasesUrl: `http://127.0.0.1:${port}/releases`
      }),
      /not found \(HTTP 404\)/
    );
  });
});

test("rejects a manifest that does not match the package version", async () => {
  const fixture = await createFixture({ platform: "linux", arch: "x64", version: "0.1.0" });
  fixture.manifest.version = "0.2.0";
  await fs.writeFile(path.join(fixture.packageRoot, "release-manifest.json"), JSON.stringify(fixture.manifest));

  await assert.rejects(
    install({
      packageRoot: fixture.packageRoot,
      platform: "linux",
      arch: "x64",
      releasesUrl: "http://127.0.0.1:1/releases"
    }),
    /does not match the installed package version/
  );
});

after(async () => {
  await Promise.all(
    temporaryDirectories.map((directory) => fs.rm(directory, { recursive: true, force: true }))
  );
});