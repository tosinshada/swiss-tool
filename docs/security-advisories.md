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
| `rsa` | 0.10.0 | Verifying RS and PS signatures, making RSA keys | RUSTSEC-2023-0071 ("Marvin", timing leak in private-key operations) is fixed from 0.10.0, which moved to constant-time `crypto-bigint`. Swiss Tool never decrypts or signs with RSA in any case. |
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
