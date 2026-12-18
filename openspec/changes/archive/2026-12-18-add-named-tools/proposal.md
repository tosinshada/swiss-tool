# Proposal

## Why

Step 3 proved the pattern with Base64: logic in `swiss-core`, a page in `swiss-tool`, headless tests and rendered scenes compared with the canvas. Step 4 of the build order builds the four tools you named, which are the reason the app exists: JWT, certificate viewer, key generator and QR code. Until they work, the Security and QR codes groups open placeholder pages, and tokens, certificates and keys still go to websites.

## What Changes

- **JWT tool.** Paste a token and see its header and claims as highlighted JSON, with `iat`, `nbf` and `exp` shown as readable dates and relative times, and a banner when the token has expired or is not valid yet. Check the signature with a shared secret (text or Base64) or a public key (PEM public key, PEM certificate, a JWK or a JWK Set, choosing the key by the token's `kid`) for the HS, RS, PS, ES and EdDSA families. Signing tokens stays out of v1, as agreed.
- **Certificate viewer.** Open PEM (pasted or from a file), DER and password-protected `.pfx` / `.p12` files, including chains and files made with older (3DES, RC2) and current (AES) encryption. Show the chain, then subject, issuer, validity with an expiry status, alternative names, key details, serial number, extensions, and SHA-1 and SHA-256 fingerprints. For `.pfx` files, say whether a private key is included but never show it. Passwords are used once and never saved.
- **Key generator.** Create RSA (2048, 3072, 4096), EC (P-256, P-384) and Ed25519 key pairs and export them as PEM (PKCS#8), OpenSSH or JWK. Create random secrets in hex or Base64. RSA keys are made in the background. Private keys and secrets are hidden until revealed, and are copied with Rune's expiring clipboard copy.
- **QR code.** Make a code from text or a URL, with error correction, size and margin options, then copy it as an image or save it as PNG or SVG. Read codes from an image file, a dropped image or a pasted screenshot.
- **Settings.** Add the "Clear copied secrets" choice from the approved design (after 10 seconds, 30 seconds, 2 minutes, or never; 30 seconds by default), saved between runs and used by every secret copy.
- **Design addition.** The approved key generator screen offers JWK as a third export format, which `docs/v1-features.md` did not list. This change follows the design and updates the document.
- **States.** Each tool gets empty, filled, error and working states, rendered in light and dark as scenes and compared with the canvas. Where the canvas did not draw a state (the JWT key entry, the QR Read mode, an empty certificate viewer), it follows `docs/ui-rules.md`.

## Capabilities

### New Capabilities

- `tools/jwt`: decoding tokens, showing claims and dates, validity warnings, and signature verification with secrets and public keys.
- `tools/certificate`: opening certificate files and pasted PEM, password-protected files, the chain, certificate details and fingerprints.
- `tools/keys`: generating key pairs and secrets, export formats, hiding and revealing private material, and secret copies.
- `tools/qr`: generating QR codes with their options and exports, and reading codes from images.

### Modified Capabilities

- `app/settings`: the Settings page gains the "Clear copied secrets" row, and the list of what the app saves gains that setting.

## Impact

- **Code:** `swiss-core` gains `jwt`, `certificate`, `keys` and `qr` modules (pure logic, no interface code) and a shared `der`/`pem` and date-formatting helper. `swiss-tool` gains four tool pages under `tools/`, a shared secret-copy helper, the Settings row, and new scenes.
- **Dependencies:** established Rust crates for cryptography, certificates and QR codes. Likely candidates are the RustCrypto crates (`rsa`, `p256`, `p384`, `ed25519-dalek`, `sha1`, `sha2`, `hmac`, `pkcs8`, `spki`), `ssh-key`, `x509-parser`, `p12-keystore`, `qrcode` and `rqrr`. Each is checked for security advisories before it is added. The `rsa` crate's known timing advisory (RUSTSEC-2023-0071) must be assessed and recorded; see the design.
- **Settings file:** one new key, `clear_secrets_after`. Older files load with the 30-second default.
- **Docs:** `docs/v1-features.md` (build status, JWK export, UTC dates) and `docs/ui-rules.md` (states settled by these tools, such as hidden secrets and the signature result).
- **Risk:** the first real use of Rune's expiring clipboard copy, image copy and pasted images on Windows. Each is checked by hand in the real app.
