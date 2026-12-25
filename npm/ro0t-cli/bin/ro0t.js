#!/usr/bin/env node
"use strict";

const fs = require("node:fs");
const path = require("node:path");
const { spawn } = require("node:child_process");

function getBinaryPath(
  packageRoot = path.resolve(__dirname, ".."),
  platform = process.env.RO0T_TEST_PLATFORM || process.platform,
  arch = process.env.RO0T_TEST_ARCH || process.arch
) {
  const { resolvePlatform } = require("../scripts/resolve-platform");
  const target = resolvePlatform(platform, arch);
  return path.join(packageRoot, "vendor", target.id, target.binary);
}

function runCli(binaryPath, args, spawnProcess = spawn, signalSource = process) {
  return new Promise((resolve, reject) => {
    let child;
    try {
      child = spawnProcess(binaryPath, args, {
        stdio: "inherit",
        windowsHide: true
      });
    } catch (error) {
      reject(error);
      return;
    }

    const signalHandlers = new Map();
    const signals = process.platform === "win32"
      ? ["SIGINT", "SIGTERM", "SIGBREAK"]
      : ["SIGINT", "SIGTERM", "SIGHUP"];
    for (const signal of signals) {
      const handler = () => {
        if (child.exitCode === null && child.signalCode === null) {
          child.kill(signal);
        }
      };
      signalHandlers.set(signal, handler);
      signalSource.on(signal, handler);
    }
    const removeSignalHandlers = () => {
      for (const [signal, handler] of signalHandlers) {
        signalSource.removeListener(signal, handler);
      }
    };

    child.once("error", (error) => {
      removeSignalHandlers();
      reject(new Error(`Unable to start the ro0t binary: ${error.message}`));
    });
    child.once("close", (code, signal) => {
      removeSignalHandlers();
      resolve({ code, signal });
    });
  });
}

async function main(args = process.argv.slice(2), options = {}) {
  const packageRoot = options.packageRoot || path.resolve(__dirname, "..");
  const env = options.env || process.env;
  if (!options.binaryPath && options.autoUpdate !== false) {
    const { maybeAutoUpdate } = require("../scripts/auto-update");
    await maybeAutoUpdate({
      packageRoot,
      args,
      env,
      log: options.log,
      configPath: options.configPath,
      registryUrl: options.registryUrl,
      releasesUrl: options.releasesUrl,
      checkTimeoutMs: options.checkTimeoutMs,
      downloadTimeoutMs: options.downloadTimeoutMs,
      disabled: options.autoUpdateDisabled
    });
  }
  const binaryPath =
    options.binaryPath ||
    getBinaryPath(packageRoot, env.RO0T_TEST_PLATFORM || process.platform, env.RO0T_TEST_ARCH || process.arch);
  if (!fs.existsSync(binaryPath)) {
    throw new Error(
      `The ro0t binary is missing at ${binaryPath}. Reinstall with "npm install -g ro0t-cli" or run "npm rebuild -g ro0t-cli".`
    );
  }
  try {
    if (!fs.statSync(binaryPath).isFile()) {
      throw new Error("not a file");
    }
    fs.accessSync(binaryPath, fs.constants.X_OK);
  } catch {
    throw new Error(
      `The ro0t binary is not executable at ${binaryPath}. Reinstall with "npm install -g ro0t-cli" or run "npm rebuild -g ro0t-cli".`
    );
  }

  return runCli(binaryPath, args, options.spawnProcess || spawn, options.signalSource || process);
}

if (require.main === module) {
  main()
    .then(({ code, signal }) => {
      if (signal && process.platform !== "win32") {
        process.kill(process.pid, signal);
      } else {
        process.exitCode = code === null ? 1 : code;
      }
    })
    .catch((error) => {
      console.error(`ro0t: ${error.message}`);
      process.exitCode = 1;
    });
}

module.exports = { getBinaryPath, main, runCli };
