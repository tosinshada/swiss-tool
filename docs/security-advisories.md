# Security advisories

Swiss Tool handles tokens, keys and certificates, so every third-party crate is checked against
the [RustSec advisory database](https://rustsec.org/) before it is added or upgraded.

## How to check

```powershell
cargo install cargo-audit --locked
cargo audit
```

`cargo audit` must report no vulnerabilities. If one appears, either upgrade, or record here why it
does not apply and add it to `ignore` in `.cargo/audit.toml`. There are no ignores today.

## Checked crates

Checked on 18 December 2026 (advisory database of that day, 1,662 advisories, 208 crates in
`Cargo.lock`): no vulnerabilities.

| Crate | Version | Used for | Notes |
|---|---|---|---|
| `rsa` | 0.10.0 | Verifying RS and PS signatures, making RSA keys, signing tokens | RUSTSEC-2023-0071 ("Marvin", timing leak in private-key operations) is fixed from 0.10.0, which moved to constant-time `crypto-bigint`. Since JWT's Create was added, Swiss Tool signs with RSA. It signs only on this PC, when the user gives it a key, with nobody else to time it, and with blinding from the OS random source. It never decrypts with RSA. |
| `p256`, `p384` | 0.14.0 | ES256 and ES384, EC keys | |
| `ed25519-dalek` | 3.0.0 | EdDSA, Ed25519 keys | RUSTSEC-2022-0093 affects versions before 2.0 only. |
| `sha1`, `sha2`, `hmac` | 0.11, 0.11, 0.13 | Fingerprints, HS signatures, JWK thumbprints | SHA-1 is used only for certificate fingerprints, never for security decisions. |
| `pkcs1`, `pkcs8`, `spki`, `der` | 0.8, 0.11, 0.8, 0.8 | Key encodings | |
| `rand_core`, `getrandom` | 0.10, 0.4 | The OS random source for keys and secrets | |
| `zeroize` | 1.9 | Wiping private material from memory | |
| `ssh-key` | 0.7.0 | OpenSSH key export | |
| `x509-parser` | 0.18.1 | Reading certificates | |
| `p12-keystore` | 0.4.3 | Opening `.pfx` / `.p12` files, including the older RC2 and 3DES encryption | Keeps decrypted private keys in a plain `Vec` that is not wiped on drop. The viewer never uses them: `certificate::open` only notes that a key was there and drops it at once. |
| `qrcode` | 0.15.0 | Making QR codes | Default features off: no `image` crate. |
| `rqrr` | 0.11.0 | Reading QR codes | Default features off: no `image` crate. |

### Added in step 5 (the remaining tools)

Checked on 18 December 2026 (advisory database of that day, 1,662 advisories, 226 crates in
`Cargo.lock`): no vulnerabilities.

| Crate | Version | Used for | Notes |
|---|---|---|---|
| `md-5`, `sha3` | 0.11, 0.11 | The Hash tool | Same RustCrypto line as `sha1` and `sha2` (`digest` 0.11). MD5 and SHA-1 are shown as checksums only, and the page says they are not safe for security use. |
| `regex`, `regex-syntax` | 1.13.2, 0.8.12 | The Regex tester | Matching runs in linear time, so a pattern cannot hang the app. Patterns are compiled with a 10 MB size limit. |
| `jiff` | 1.1.1 | Time zones in Date and timestamp | Built with its own copy of the time zone database (`tzdb-bundle-always`), so every PC sees the same zones offline. The database is as new as the `jiff` release; upgrading `jiff` updates it. |
| `yaml-rust2` | 0.13.2 | Reading YAML in JSON ↔ YAML | Only the event parser is used. Alias expansion is done by Swiss Tool with a 10 MB limit, so a YAML "alias bomb" cannot exhaust memory. |
| `htmlize` | 1.1.0 | The HTML named character reference table | `unescape` feature. Brings in `phf` and `memchr`. Swiss Tool reads the table and does its own decoding, to count references. |
| `rune-url` | pinned Rune | URL parsing and percent-encoding | Part of the pinned Rune revision, with no dependencies. |

### Added in step 6 (release)

Checked on 18 December 2026 (advisory database of that day, 1,662 advisories, 239 crates in
`Cargo.lock`): no vulnerabilities.

| Crate or tool | Version | Used for | Notes |
|---|---|---|---|
| `winresource` | 0.1.34 | Compiling the icon and version details into `SwissTool.exe` | Build-time only (a build dependency), so none of its code ships in the app. Default features off: no `toml`. Brings in `version_check`. Uses `rc.exe` from the Windows SDK. |
| `cargo-about` | 0.9.3 | Generating `THIRD-PARTY-NOTICES.txt` for the release downloads | A developer tool installed with `cargo install cargo-about --version 0.9.3 --locked --features cli`, not a dependency of the app. The release workflow downloads its makers' own build instead, `cargo-about-0.9.3-x86_64-pc-windows-msvc.tar.gz`, and checks its SHA-256: `9e2942533ef1c592c4a70bdb384cae1550a3f5fc9ae40379b6662e3d2f16fe02`. Change the version and the hash here and in the workflow together. No advisories in the database. |
| Inno Setup | 6.7.1 | Building the installer | A developer tool from [jrsoftware.org](https://jrsoftware.org), already on GitHub's Windows runners; here, `winget install --id JRSoftware.InnoSetup --version 6.7.1 --scope user`. Its own installer and uninstaller code ships in the setup `.exe` and the installed uninstaller, not in the app. Added on 19 December 2026. `cargo audit` does not cover it, so check its [release notes](https://jrsoftware.org/files/is6-whatsnew.htm) before a release. |

### Checked for the developer data tools

Checked on 24 December 2026. String escape, the JSON tree, CSV ↔ JSON and the XML
and SQL formatters add no crates: their readers are Swiss Tool's own. JWT's Create signs with the
crates above.
