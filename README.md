# Swiss Tool

Everyday developer tools for Windows that work entirely offline, so your tokens and keys stay on your PC.

Paste anything on the home screen and it suggests the right tool.

<p align="center">
  <img src="assets/screenshots/home.png" alt="Home screen in the dark theme, with favourite and recent tools" width="49%">
  <img src="assets/screenshots/jwt.png" alt="JWT tool in the light theme, showing a decoded token with a verified signature" width="49%">
</p>

- **Encode and decode:** Base64, URL, HTML entities, string escape
- **Security:** JWT (decode, verify, create), certificate viewer, key generator, hash, password generator
- **QR codes:** generate and read
- **Data and conversion:** JSON formatter and tree, JSON ↔ YAML, CSV ↔ JSON, XML formatter, SQL formatter, date and timestamp, number base, UUID
- **Text:** regex tester, text compare

## Install

Download the installer or the portable zip from [Releases](https://github.com/tosinshada/swiss-tool/releases). Both need 64-bit Windows 11 on an x64 PC.

Windows may warn you the first time, because the app is signed with the project's own certificate. Select **More info**, then **Run anyway**. The release notes explain how to check your download.

## Build from source

You need [Rust](https://rustup.rs) and the Visual Studio C++ build tools.

```sh
git clone https://github.com/tosinshada/swiss-tool
cd swiss-tool
cargo run -p swiss-tool
```

Run the tests with `cargo test --workspace`.

[Features](docs/v1-features.md) · [UI rules](docs/ui-rules.md) · [Security advisories](docs/security-advisories.md) · [Releasing](docs/v1-features.md#releasing)

Built with [Rune](https://github.com/anomalyco/rune) and inspired by [DevToys](https://github.com/DevToys-app/DevToys).

[MIT](LICENSE), © Tosin Shada.
