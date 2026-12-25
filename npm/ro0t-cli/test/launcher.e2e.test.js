"use strict";

const assert = require("node:assert/strict");
const { execFile } = require("node:child_process");
const { promisify } = require("node:util");
const fs = require("node:fs/promises");
const os = require("node:os");
const path = require("node:path");
const { after, test } = require("node:test");
const { resolvePlatform } = require("../scripts/resolve-platform");

const nativeBinary = process.env.RO0T_TEST_BINARY;
const temporaryDirectories = [];

async function temporaryDirectory() {
  const directory = await fs.mkdtemp(path.join(os.tmpdir(), "ro0t-launcher-test-"));
  temporaryDirectories.push(directory);
  return directory;
}

async function makePackage(directory, withBinary) {
  const packageRoot = path.join(directory, "package");
  await fs.mkdir(path.join(packageRoot, "vendor"), { recursive: true });
  await fs.cp(path.resolve(__dirname, "..", "bin"), path.join(packageRoot, "bin"), { recursive: true });
  await fs.cp(
    path.resolve(__dirname, "..", "scripts"),
    path.join(packageRoot, "scripts"),
    { recursive: true }
  );
  await fs.copyFile(
    path.resolve(__dirname, "..", "package.json"),
    path.join(packageRoot, "package.json")
  );
  if (withBinary) {
    const target = resolvePlatform(
      process.env.RO0T_TEST_PLATFORM || process.platform,
      process.env.RO0T_TEST_ARCH || process.arch
    );
    await fs.mkdir(path.join(packageRoot, "vendor", target.id), { recursive: true });
    await fs.copyFile(nativeBinary, path.join(packageRoot, "vendor", target.id, target.binary));
  }
  return packageRoot;
}

const execFileAsync = promisify(execFile);
const runLauncher = (packageRoot, args) =>
  execFileAsync(process.execPath, [path.join(packageRoot, "bin/ro0t.js"), ...args], {
    env: { ...process.env, RO0T_NO_AUTO_UPDATE: "1" }
  });

after(async () => {
  await Promise.all(
    temporaryDirectories.map((directory) => fs.rm(directory, { recursive: true, force: true }))
  );
});

test("launcher executes a real binary and forwards help/version/exit codes", {
  skip: !nativeBinary
}, async () => {
  const directory = await temporaryDirectory();
  const packageRoot = await makePackage(directory, true);
  const packageJson = JSON.parse(await fs.readFile(path.join(packageRoot, "package.json"), "utf8"));

  const version = await runLauncher(packageRoot, ["--version"]);
  assert.equal(version.stdout.trim(), `ro0t ${packageJson.version}`);

  const help = await runLauncher(packageRoot, ["--help"]);
  assert.match(help.stdout, /Usage: ro0t/);

  const scanHelp = await runLauncher(packageRoot, ["scan", "--help"]);
  assert.match(scanHelp.stdout, /Usage: ro0t scan/);

  await assert.rejects(runLauncher(packageRoot, ["definitely-not-a-command"]), (error) => error.code === 2);
});

test("launcher reports a missing installed binary", async () => {
  const directory = await temporaryDirectory();
  const packageRoot = await makePackage(directory, false);

  await assert.rejects(runLauncher(packageRoot, ["--version"]), /binary is missing/);
});