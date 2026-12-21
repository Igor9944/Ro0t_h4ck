# ro0t-cli

The npm distribution wrapper for the Rust-powered `ro0t` CLI.

## Install

```sh
npm install -g ro0t-cli
ro0t --help
ro0t --version
ro0t doctor
```

Node.js 18 or newer and npm are required. Installation downloads the matching
archive from the official GitHub Release, verifies its SHA-256 against the
release manifest embedded in the npm package, extracts the binary, and checks
`ro0t --version`. No Rust or Cargo installation is needed.

The first release is not published yet. Once available, the package supports
Windows, Linux, and macOS on x64 and ARM64, subject to successful release CI
for each target.

`ro0t update` only checks the published npm version and prints the package
manager command; it never installs an update automatically:

```sh
npm update -g ro0t-cli
```

Uninstall with `npm uninstall -g ro0t-cli`.

The scanner's current active TCP probes are restricted to loopback addresses.
See the [main project documentation](https://github.com/Igor9944/Ro0t_h4ck)
for implemented commands and security limits.
