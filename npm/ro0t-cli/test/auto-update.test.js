"use strict";

const assert = require("node:assert/strict");
const { execFile } = require("node:child_process");
const { createHash } = require("node:crypto");
const fs = require("node:fs/promises");
const http = require("node:http");
const os = require("node:os");
const path = require("node:path");
const { after, test } = require("node:test");
const { promisify } = require("node:util");
const {
  compareVersions,
  defaultConfigPath,
  parseIntegrity,
  readConfigAutoUpdate,
  verifyIntegrity,
  maybeAutoUpdate
} = require("../scripts/auto-update");
const { createArchive, tarCommand } = require("../scripts/archive");
const { resolvePlatform } = require("../scripts/resolve-platform");

const execFileAsync = promisify(execFile);
const nativeBinary = process.env.RO0T_TEST_BINARY;
const platform = process.env.RO0T_TEST_PLATFORM || process.platform;
const arch = process.env.RO0T_TEST_ARCH || process.arch;
const temporaryDirectories = [];

let cachedNativeVersion;
async function nativeVersion() {
  if (!cachedNativeVersion) {
    cachedNativeVersion = execFileAsync(nativeBinary, ["--version"], {
      encoding: "utf8",
      timeout: 10000,
      windowsHide: true
    }).then(({ stdout }) => stdout.trim().replace(/^ro0t\s+/, ""));
  }
  return cachedNativeVersion;
}

async function temporaryDirectory() {
  const directory = await fs.mkdtemp(path.join(os.tmpdir(), "ro0t-auto-update-test-"));
  temporaryDirectories.push(directory);
  return directory;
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
      server.closeAllConnections?.();
    });
  }
}

async function createUpdateFixture(options = {}) {
  const {
    fromVersion = "0.0.1",
    releaseVersion = "0.2.0",
    binarySource = null,
    archiveSha256 = null,
    manifestVersion = null,
    tarballIntegrity = null,
    includeManifest = true,
    metadataVersion = null
  } = options;
  const target = resolvePlatform(platform, arch);
  const directory = await temporaryDirectory();
  const packageRoot = path.join(directory, "package");
  const archiveDirectory = path.join(directory, "archive");
  const stageDirectory = path.join(directory, "stage");
  await fs.mkdir(packageRoot, { recursive: true });
  await fs.mkdir(archiveDirectory, { recursive: true });
  await fs.writeFile(
    path.join(packageRoot, "package.json"),
    JSON.stringify({ name: "ro0t-cli", version: fromVersion })
  );

  const archiveName = `ro0t-v${releaseVersion}-${target.id}.tar.gz`;
  if (binarySource) {
    await fs.copyFile(binarySource, path.join(archiveDirectory, target.binary));
  } else {
    await fs.writeFile(path.join(archiveDirectory, target.binary), `future-binary-${releaseVersion}`);
  }
  const archiveLocalPath = path.join(directory, archiveName);
  await createArchive(archiveDirectory, archiveLocalPath, target.binary);
  const archive = await fs.readFile(archiveLocalPath);

  const manifest = {
    schemaVersion: 1,
    version: manifestVersion || releaseVersion,
    assets: [
      {
        platform: target.id,
        file: archiveName,
        binary: target.binary,
        sha256: archiveSha256 || createHash("sha256").update(archive).digest("hex")
      }
    ]
  };

  await fs.mkdir(path.join(stageDirectory, "package"), { recursive: true });
  let member;
  if (includeManifest) {
    await fs.writeFile(
      path.join(stageDirectory, "package", "release-manifest.json"),
      JSON.stringify(manifest)
    );
    member = "package/release-manifest.json";
  } else {
    await fs.writeFile(path.join(stageDirectory, "package", "README.md"), "no manifest here");
    member = "package/README.md";
  }
  const tarballLocalPath = path.join(directory, `ro0t-cli-${releaseVersion}.tgz`);
  await execFileAsync(tarCommand(), ["-czf", tarballLocalPath, "-C", stageDirectory, member], {
    encoding: "utf8",
    maxBuffer: 1024 * 1024,
    timeout: 30000,
    windowsHide: true
  });
  const tarball = await fs.readFile(tarballLocalPath);
  const tarballPath = `/ro0t-cli/-/ro0t-cli-${releaseVersion}.tgz`;
  const releaseArchivePath = `/releases/v${releaseVersion}/${archiveName}`;

  return {
    directory,
    packageRoot,
    target,
    archiveName,
    archive,
    tarball,
    tarballPath,
    releaseArchivePath,
    metadata(port) {
      return {
        name: "ro0t-cli",
        version: metadataVersion || releaseVersion,
        dist: {
          tarball: `http://127.0.0.1:${port}${tarballPath}`,
          integrity:
            tarballIntegrity ||
            `sha512-${createHash("sha512").update(tarball).digest("base64")}`
        }
      };
    }
  };
}

async function withRegistry(fixture, callback) {
  const requests = [];
  await withServer(
    (request, response) => {
      requests.push(request.url);
      if (request.url === "/ro0t-cli/latest") {
        response
          .writeHead(200, { "content-type": "application/json" })
          .end(JSON.stringify(fixture.metadata(request.socket.localPort)));
      } else if (request.url === fixture.tarballPath) {
        response.writeHead(200, { "content-length": fixture.tarball.length }).end(fixture.tarball);
      } else if (request.url === fixture.releaseArchivePath) {
        response.writeHead(200, { "content-length": fixture.archive.length }).end(fixture.archive);
      } else {
        response.writeHead(404).end();
      }
    },
    (port) => callback(`http://127.0.0.1:${port}`, requests)
  );
}

function updateOptions(fixture, baseUrl, overrides = {}) {
  return {
    packageRoot: fixture.packageRoot,
    platform,
    arch,
    registryUrl: baseUrl,
    releasesUrl: `${baseUrl}/releases`,
    env: {},
    configPath: path.join(fixture.directory, "absent-config.toml"),
    checkTimeoutMs: 1500,
    log: () => {},
    ...overrides
  };
}

after(async () => {
  await Promise.all(
    temporaryDirectories.map((directory) => fs.rm(directory, { recursive: true, force: true }))
  );
});

test("compareVersions orders stable, prerelease, and invalid versions", () => {
  assert.equal(compareVersions("0.1.5", "0.1.6"), -1);
  assert.equal(compareVersions("0.1.6", "0.1.5"), 1);
  assert.equal(compareVersions("0.1.6", "0.1.6"), 0);
  assert.equal(compareVersions("10.0.0", "2.0.0"), 1);
  assert.equal(compareVersions("0.2.0-rc.1", "0.2.0"), -1);
  assert.equal(compareVersions("0.2.0", "0.2.0-rc.1"), 1);
  assert.equal(compareVersions("0.2.0-rc.2", "0.2.0-rc.10"), -1);
  assert.equal(compareVersions("0.2.0-alpha", "0.2.0-alpha.1"), -1);
  assert.equal(compareVersions("0.2.0-1", "0.2.0-alpha"), -1);
  assert.equal(compareVersions("0.2.0+build.1", "0.2.0"), 0);
  assert.ok(Number.isNaN(compareVersions("0.1", "0.1.0")));
  assert.ok(Number.isNaN(compareVersions("0.1.0", "invalid")));
  assert.ok(Number.isNaN(compareVersions("0.1.0-", "0.1.0")));
});

test("parseIntegrity and verifyIntegrity enforce sha512 digests", () => {
  const data = Buffer.from("tarball-bytes");
  const digest = createHash("sha512").update(data).digest("base64");
  assert.equal(parseIntegrity(`sha1-abc sha512-${digest}`), digest);
  assert.equal(parseIntegrity("sha1-only"), null);
  assert.equal(parseIntegrity(undefined), null);
  assert.doesNotThrow(() => verifyIntegrity(data, digest));
  assert.throws(() => verifyIntegrity(data, "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=="), /integrity mismatch/);
});

test("configuration helpers read auto_update and platform config paths", async () => {
  const directory = await temporaryDirectory();
  const write = async (name, content) => {
    const file = path.join(directory, name);
    await fs.writeFile(file, content);
    return file;
  };

  assert.equal(
    await readConfigAutoUpdate(
      await write("false.toml", "auto_update = false\n\n[scan]\ndefault_profile = \"quick\"\n")
    ),
    false
  );
  assert.equal(
    await readConfigAutoUpdate(
      await write("scan-false.toml", "[scan]\nauto_update = \"false\" # commentaire\n")
    ),
    false
  );
  assert.equal(
    await readConfigAutoUpdate(await write("true.toml", "auto_update = true\n")),
    true
  );
  assert.equal(
    await readConfigAutoUpdate(await write("absent-key.toml", "[scan]\ndefault_profile = \"quick\"\n")),
    undefined
  );
  assert.equal(await readConfigAutoUpdate(path.join(directory, "missing.toml")), undefined);

  assert.equal(
    defaultConfigPath({ RO0T_CLI_CONFIG_PATH: "C:/custom/config.toml" }, "win32"),
    "C:/custom/config.toml"
  );
  assert.equal(
    defaultConfigPath({ LOCALAPPDATA: "C:/Users/test/AppData/Local" }, "win32"),
    path.join("C:/Users/test/AppData/Local", "Ro0t_CLI", "config.toml")
  );
  assert.equal(
    defaultConfigPath({ XDG_DATA_HOME: "/home/test/.data" }, "linux"),
    path.join("/home/test/.data", "Ro0t_CLI", "config.toml")
  );
  assert.equal(
    defaultConfigPath({ HOME: "/home/test" }, "linux"),
    path.join("/home/test", ".local", "share", "Ro0t_CLI", "config.toml")
  );
});

test("maybeAutoUpdate is skipped for help, version, opt-out env, and disabled config", async () => {
  const fixture = await createUpdateFixture();
  const baseOptions = updateOptions(fixture, "http://127.0.0.1:1");

  assert.equal((await maybeAutoUpdate({ ...baseOptions, args: ["--help"] })).status, "skipped");
  assert.equal((await maybeAutoUpdate({ ...baseOptions, args: ["scan", "-h"] })).status, "skipped");
  assert.equal((await maybeAutoUpdate({ ...baseOptions, args: ["--version"] })).status, "skipped");
  assert.equal((await maybeAutoUpdate({ ...baseOptions, args: ["-V"] })).status, "skipped");
  assert.equal(
    (await maybeAutoUpdate({ ...baseOptions, env: { RO0T_NO_AUTO_UPDATE: "1" } })).status,
    "disabled"
  );
  assert.equal(
    (await maybeAutoUpdate({ ...baseOptions, env: { RO0T_NO_AUTO_UPDATE: "0" } })).status,
    "error"
  );
  assert.equal((await maybeAutoUpdate({ ...baseOptions, disabled: true })).status, "disabled");

  const configFile = path.join(fixture.directory, "config.toml");
  await fs.writeFile(configFile, "auto_update = false\n");
  const configDisabled = await maybeAutoUpdate({
    ...baseOptions,
    args: ["doctor"],
    configPath: configFile
  });
  assert.equal(configDisabled.status, "disabled");
  assert.equal(configDisabled.reason, "config");
});

test("maybeAutoUpdate fails open when the npm registry is unreachable", async () => {
  const fixture = await createUpdateFixture();
  const logs = [];
  const result = await maybeAutoUpdate(
    updateOptions(fixture, "http://127.0.0.1:1", { args: ["doctor"], checkTimeoutMs: 1000, log: (line) => logs.push(line) })
  );
  assert.equal(result.status, "error");
  assert.equal(result.phase, "check");
  assert.equal(result.updated, false);
  assert.deepEqual(logs, []);
  assert.equal(await fs.readFile(path.join(fixture.packageRoot, "package.json"), "utf8").then((text) => JSON.parse(text).version), "0.0.1");
});

test("maybeAutoUpdate stays idle when the registry version is not newer", async () => {
  const fixture = await createUpdateFixture({ fromVersion: "0.2.0", releaseVersion: "0.2.0" });
  await withRegistry(fixture, async (baseUrl, requests) => {
    const result = await maybeAutoUpdate(updateOptions(fixture, baseUrl, { args: ["doctor"] }));
    assert.equal(result.status, "up-to-date");
    assert.equal(result.updated, false);
    assert.deepEqual(requests, ["/ro0t-cli/latest"]);
  });
});

test("maybeAutoUpdate prefers the installed version marker over package.json", async () => {
  const fixture = await createUpdateFixture({ fromVersion: "0.1.0", releaseVersion: "0.2.0" });
  const vendorDirectory = path.join(fixture.packageRoot, "vendor", fixture.target.id);
  await fs.mkdir(vendorDirectory, { recursive: true });
  await fs.writeFile(path.join(vendorDirectory, ".ro0t-version"), "0.2.0\n");
  await withRegistry(fixture, async (baseUrl, requests) => {
    const result = await maybeAutoUpdate(updateOptions(fixture, baseUrl, { args: ["doctor"] }));
    assert.equal(result.status, "up-to-date");
    assert.deepEqual(requests, ["/ro0t-cli/latest"]);
  });
});

test("maybeAutoUpdate rejects a tampered npm tarball and keeps the old binary", async () => {
  const fixture = await createUpdateFixture({
    releaseVersion: "0.2.0",
    tarballIntegrity: `sha512-${createHash("sha512").update("tampered").digest("base64")}`
  });
  const binaryPath = path.join(fixture.packageRoot, "vendor", fixture.target.id, fixture.target.binary);
  await fs.mkdir(path.dirname(binaryPath), { recursive: true });
  await fs.writeFile(binaryPath, "existing-binary");

  const logs = [];
  await withRegistry(fixture, async (baseUrl, requests) => {
    const result = await maybeAutoUpdate(
      updateOptions(fixture, baseUrl, { args: ["doctor"], log: (line) => logs.push(line) })
    );
    assert.equal(result.status, "error");
    assert.equal(result.phase, "update");
    assert.equal(result.to, "0.2.0");
    assert.equal(requests.includes(fixture.releaseArchivePath), false);
  });
  assert.equal(await fs.readFile(binaryPath, "utf8"), "existing-binary");
  assert.equal(logs.length, 1);
  assert.match(logs[0], /mise à jour automatique vers 0\.2\.0 impossible/);
  await assert.rejects(
    fs.access(path.join(fixture.packageRoot, "vendor", fixture.target.id, ".ro0t-version")),
    /ENOENT/
  );
});

test("maybeAutoUpdate rejects a release archive that fails SHA-256 verification", async () => {
  const fixture = await createUpdateFixture({
    releaseVersion: "0.2.0",
    archiveSha256: "0".repeat(64)
  });
  const binaryPath = path.join(fixture.packageRoot, "vendor", fixture.target.id, fixture.target.binary);
  await fs.mkdir(path.dirname(binaryPath), { recursive: true });
  await fs.writeFile(binaryPath, "existing-binary");

  const logs = [];
  await withRegistry(fixture, async (baseUrl) => {
    const result = await maybeAutoUpdate(
      updateOptions(fixture, baseUrl, { args: ["doctor"], log: (line) => logs.push(line) })
    );
    assert.equal(result.status, "error");
    assert.equal(result.phase, "update");
  });
  assert.equal(await fs.readFile(binaryPath, "utf8"), "existing-binary");
  assert.match(logs[0], /SHA-256 mismatch/);
});

test("maybeAutoUpdate rejects a manifest whose version differs from the registry", async () => {
  const fixture = await createUpdateFixture({
    releaseVersion: "0.2.0",
    manifestVersion: "0.1.0"
  });
  const binaryPath = path.join(fixture.packageRoot, "vendor", fixture.target.id, fixture.target.binary);
  await fs.mkdir(path.dirname(binaryPath), { recursive: true });
  await fs.writeFile(binaryPath, "existing-binary");

  const logs = [];
  await withRegistry(fixture, async (baseUrl) => {
    const result = await maybeAutoUpdate(
      updateOptions(fixture, baseUrl, { args: ["doctor"], log: (line) => logs.push(line) })
    );
    assert.equal(result.status, "error");
    assert.equal(result.phase, "update");
  });
  assert.equal(await fs.readFile(binaryPath, "utf8"), "existing-binary");
  assert.match(logs[0], /Release manifest is invalid or does not match/);
});

test("maybeAutoUpdate rejects an npm tarball without release-manifest.json", async () => {
  const fixture = await createUpdateFixture({
    releaseVersion: "0.2.0",
    includeManifest: false
  });
  const logs = [];
  await withRegistry(fixture, async (baseUrl) => {
    const result = await maybeAutoUpdate(
      updateOptions(fixture, baseUrl, { args: ["doctor"], log: (line) => logs.push(line) })
    );
    assert.equal(result.status, "error");
    assert.equal(result.phase, "update");
  });
  assert.match(logs[0], /release-manifest\.json/);
});

test("maybeAutoUpdate installs a newer verified binary and writes the version marker", {
  skip: !nativeBinary
}, async () => {
  const version = await nativeVersion();
  const fixture = await createUpdateFixture({
    fromVersion: "0.0.1",
    releaseVersion: version,
    binarySource: nativeBinary
  });
  const logs = [];
  await withRegistry(fixture, async (baseUrl) => {
    const result = await maybeAutoUpdate(
      updateOptions(fixture, baseUrl, { args: ["doctor"], log: (line) => logs.push(line) })
    );
    assert.equal(result.status, "updated");
    assert.equal(result.updated, true);
    assert.equal(result.from, "0.0.1");
    assert.equal(result.to, version);
    assert.equal(
      logs[0],
      `ro0t: mise à jour automatique 0.0.1 → ${version} installée.`
    );
  });

  const vendorDirectory = path.join(fixture.packageRoot, "vendor", fixture.target.id);
  const binaryPath = path.join(vendorDirectory, fixture.target.binary);
  assert.deepEqual(await fs.readFile(binaryPath), await fs.readFile(nativeBinary));
  const marker = await fs.readFile(path.join(vendorDirectory, ".ro0t-version"), "utf8");
  assert.equal(marker.trim(), version);
  const leftovers = (await fs.readdir(vendorDirectory)).filter((name) => name.endsWith(".tmp") || name.endsWith(".bak"));
  assert.deepEqual(leftovers, []);

  await withRegistry(fixture, async (baseUrl, requests) => {
    const second = await maybeAutoUpdate(updateOptions(fixture, baseUrl, { args: ["doctor"] }));
    assert.equal(second.status, "up-to-date");
    assert.deepEqual(requests, ["/ro0t-cli/latest"]);
  });
});

test("launcher updates itself automatically at startup and then runs the new binary", {
  skip: !nativeBinary
}, async () => {
  const version = await nativeVersion();
  const fixture = await createUpdateFixture({
    fromVersion: "0.0.1",
    releaseVersion: version,
    binarySource: nativeBinary
  });
  const packageRoot = fixture.packageRoot;
  await fs.cp(path.resolve(__dirname, "..", "bin"), path.join(packageRoot, "bin"), { recursive: true });
  await fs.cp(path.resolve(__dirname, "..", "scripts"), path.join(packageRoot, "scripts"), { recursive: true });

  await withRegistry(fixture, async (baseUrl) => {
    const env = { ...process.env };
    delete env.RO0T_NO_AUTO_UPDATE;
    delete env.RO0T_UPDATE_TIMEOUT_MS;
    delete env.RO0T_DEBUG_UPDATE;
    Object.assign(env, {
      RO0T_REGISTRY_URL: baseUrl,
      RO0T_RELEASES_URL: `${baseUrl}/releases`,
      RO0T_CLI_CONFIG_PATH: path.join(fixture.directory, "absent-config.toml"),
      RO0T_TEST_PLATFORM: platform,
      RO0T_TEST_ARCH: arch
    });

    const first = await execFileAsync(
      process.execPath,
      [path.join(packageRoot, "bin", "ro0t.js"), "config", "--key", "default_profile"],
      { env, encoding: "utf8", timeout: 30000 }
    );
    assert.equal(first.stdout.trim(), "quick");
    assert.match(
      first.stderr,
      new RegExp(`mise à jour automatique 0\\.0\\.1 → ${version.replace(/\./g, "\\.")} installée`)
    );

    const marker = await fs.readFile(
      path.join(packageRoot, "vendor", fixture.target.id, ".ro0t-version"),
      "utf8"
    );
    assert.equal(marker.trim(), version);

    const second = await execFileAsync(
      process.execPath,
      [path.join(packageRoot, "bin", "ro0t.js"), "--version"],
      { env, encoding: "utf8", timeout: 30000 }
    );
    assert.equal(second.stdout.trim(), `ro0t ${version}`);
    assert.equal(second.stderr.includes("mise à jour automatique"), false);
  });
});
