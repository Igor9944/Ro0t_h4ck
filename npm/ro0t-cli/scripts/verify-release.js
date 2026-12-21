"use strict";

const fs = require("node:fs");
const path = require("node:path");
const { verifySha256 } = require("./verify-binary");

const EXPECTED_PLATFORMS = {
  "windows-x64": "ro0t.exe",
  "windows-arm64": "ro0t.exe",
  "linux-x64": "ro0t",
  "linux-arm64": "ro0t",
  "macos-x64": "ro0t",
  "macos-arm64": "ro0t"
};

function verifyRelease(directory, version) {
  if (!/^\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?$/.test(version)) {
    throw new Error(`Invalid release version "${version}".`);
  }
  const manifest = JSON.parse(fs.readFileSync(path.join(directory, "release-manifest.json"), "utf8"));
  if (manifest.schemaVersion !== 1 || manifest.version !== version || !Array.isArray(manifest.assets)) {
    throw new Error("Release manifest is invalid or does not match the requested version.");
  }
  if (manifest.assets.length !== Object.keys(EXPECTED_PLATFORMS).length) {
    throw new Error("Release manifest must contain exactly the six supported native targets.");
  }

  const seen = new Set();
  for (const asset of manifest.assets) {
    if (!asset || typeof asset !== "object") {
      throw new Error("Release manifest contains an invalid asset entry.");
    }
    const binary = EXPECTED_PLATFORMS[asset.platform];
    if (!binary || seen.has(asset.platform)) {
      throw new Error(`Release manifest contains an unknown or duplicate platform: ${asset.platform}.`);
    }
    const expectedFile = `ro0t-v${version}-${asset.platform}.tar.gz`;
    if (asset.file !== expectedFile || asset.binary !== binary) {
      throw new Error(`Release manifest contains unexpected asset metadata for ${asset.platform}.`);
    }
    const contents = fs.readFileSync(path.join(directory, expectedFile));
    verifySha256(contents, asset.sha256);
    seen.add(asset.platform);
  }
  if (seen.size !== Object.keys(EXPECTED_PLATFORMS).length) {
    throw new Error("Release manifest is missing a supported platform.");
  }
  return manifest;
}

if (require.main === module) {
  const [directory, version] = process.argv.slice(2);
  try {
    const manifest = verifyRelease(directory, version);
    console.log(`Verified ${manifest.assets.length} release archives for ${manifest.version}.`);
  } catch (error) {
    console.error(`Release verification failed: ${error.message}`);
    process.exitCode = 1;
  }
}

module.exports = { verifyRelease };
