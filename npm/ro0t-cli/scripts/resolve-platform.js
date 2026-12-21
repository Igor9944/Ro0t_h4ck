"use strict";

const TARGETS = {
  "win32-x64": { id: "windows-x64", binary: "ro0t.exe" },
  "win32-arm64": { id: "windows-arm64", binary: "ro0t.exe" },
  "linux-x64": { id: "linux-x64", binary: "ro0t" },
  "linux-arm64": { id: "linux-arm64", binary: "ro0t" },
  "darwin-x64": { id: "macos-x64", binary: "ro0t" },
  "darwin-arm64": { id: "macos-arm64", binary: "ro0t" }
};

function resolvePlatform(platform = process.platform, arch = process.arch) {
  const target = TARGETS[`${platform}-${arch}`];
  if (!target) {
    throw new Error(`Unsupported platform or architecture: ${platform}/${arch}.`);
  }
  return { ...target, platform, arch };
}

module.exports = { resolvePlatform };
