# Design

## Context

Step 3 left a working pattern (see `openspec/changes/archive/2026-12-18-add-app-shell-and-base64/design.md`):

- **Logic:** pure code in `swiss-core` (`base64`, `catalog`, `history`, `search`), with unit tests.
- **Pages:** each tool is a module in `swiss-tool/src/tools/<id>/` with `mod.rs` (state, actions, background jobs through `Latest`), `view.rs` (layout) and `tests.rs` (headless `Runtime` tests). Shared controls live in `ui.rs` (`page_header`, `card`, `segmented`, buttons, notes) and tokens in `theme.rs`.
- **Scenes and rules:** named scenes in `scenes.rs`, rendered by `scripts/render-scenes.ps1`. `docs/ui-rules.md` records the states.

JWT, Certificate viewer, Key generator and QR code are in the catalog but open the placeholder page. The approved canvas draws the filled state of each: JWT with an expired RS256 token and a verified signature, the certificate viewer with a three-certificate `.pfx` and its password dialog, the key generator with an RSA 3072 key and the private key hidden, and QR Make with a URL. It also draws the Settings row "Clear copied secrets" (10 seconds, 30 seconds, 2 minutes, Never). It does not draw the JWT key entry, the empty certificate viewer, or QR Read with a result.

Rune facts that shape this design, checked against the pinned source (`24865d7`):

- **Secret copies:** `Tx::copy_secret(text, clear_after) -> SecretCopy` excludes the text from clipboard history and clears it after the delay if unchanged. `SecretCopy` reports `SecretState` (`Pending`, `Holding`, `Cleared`, replaced). `Tx::clear_secret_clipboard` clears the last secret early.
- **Images on the clipboard:** `Tx::copy_image_then(&Image, ..)` copies an image and reports the result. Pasted images arrive as `ClipboardContent::image()`, a PNG with its size, but only to a paste hook (`El::on_paste_content`). `Tx::request_paste` routes a paste to the focused field or the root hook.
- **Images:** `ImageCache::load(bytes)` decodes PNG, JPEG, GIF and WebP off the UI thread. `Image::wait` and `Image::to_rgba` give the pixels. `rune-image` has `encode_png_rgba8`, and `rune-svg` has `render_svg_rgba`, which tests can use to read back a saved SVG.
- **Small crates already in the tree:** `rune-json` keeps object key order (`Value`) and writes pretty JSON. `rune-time` has `CivilDateTime` for calendar dates. `rune-base64` is already used. `rune-sha` has SHA-256 and SHA-512 only (no SHA-1 or SHA-384). `rune-rand` reads the OS random source.
- **Tools on this PC:** OpenSSL 3.5.5 and `ssh-keygen` are installed, so the acceptance checks against them can run here. `cargo audit` is not installed.

## Goals / Non-Goals

**Goals:**

- Build the four tools to their specs, following the step 3 pattern so later tools have four more examples to copy.
- Keep every parser, verifier, generator and formatter in `swiss-core`, tested against published vectors and files made by OpenSSL and `ssh-keygen`.
- Make private material hard to leak: never in saved settings, never in the element tree while hidden, cleared from the clipboard on schedule, and dropped from memory when replaced.

**Non-Goals:**

- Signing tokens, encrypted tokens (JWE), certificate signing requests, and passphrase-protected private key export.
- Checking certificate trust, revocation, or that each certificate in a chain was signed by the next.
- PKCS#7 (`.p7b`) bundles, reading QR codes from a camera, and barcode types other than QR.
- Local time zones. JWT and certificate dates are shown in UTC (decision 4). The Date and timestamp tool (step 5) handles zones.
- Smart paste detectors for these tools (step 5).

## Decisions

### 1. Module layout

`swiss-core` gains pure modules, each with unit tests and no interface code:

- `when`: UTC date formatting ("17 Dec 2026, 09:30:00 UTC", "17 Dec, 08:30", the year added when it differs from now's) and relative durations in both directions ("9 hours ago", "in 41 days"), built on `rune-time`. "Now" is always a parameter. `history::relative_time` stays as it is for the Home page wording.
- `pubkey`: one parser for public keys used by both JWT and the certificate viewer: SubjectPublicKeyInfo and PKCS#1 DER, PEM wrappers, and JWK. It returns `PublicKey { kind: Rsa { bits } | EcP256 | EcP384 | Ed25519 | Other(oid), .. }` with a description such as "RSA 2048-bit".
- `pem`: splits text into labelled PEM blocks, tolerating text around them and Windows line endings.
- `jwt`: `parse` (parts, Base64url, JSON), `claims` (date notes and the validity state, given now), `key` (secret and public key input, JWK Set selection) and `verify`.
- `certificate`: `open` (format detection, PEM, DER, PKCS#12), `chain` (ordering), and `details` (a display model of plain strings, so the page only lays text out).
- `keys`: `generate` and `export` (PEM, OpenSSH, JWK with thumbprint) and `secret`.
- `qr`: `make` (module matrix, PNG pixels, SVG text, capacity errors) and `read` (decoding from a greyscale buffer).

`swiss-tool` gains `tools/jwt/`, `tools/certificate/`, `tools/keys/` and `tools/qr/`, each laid out like `tools/base64/`. Shared pieces added to `ui.rs`:

- `json_view`: highlighted, indented JSON from a `rune_json::Value`, with an optional note column used by the JWT payload.
- `banner`: the warning and error strips.
- `drop_area`: the dashed drop target.
- `secret_card`: the hidden or revealed card with Reveal, Copy and Save.

Shared actions go in `secrets.rs` (`copy_secret`, decision 6) and `clock.rs` (decision 4).

*Alternative:* a separate crypto crate. Rejected for the same reason as a crate per tool in step 3: modules give the separation without the overhead.

### 2. Cryptography from the RustCrypto crates

Use the RustCrypto crates throughout: `rsa`, `p256` and `p384` (with `ecdsa`), `ed25519-dalek`, `sha1`, `sha2`, `hmac`, `pkcs1`, `pkcs8`, `spki` and `der`, with `rand_core`'s `OsRng` for key generation. They are pure Rust, build with the existing toolchain without CMake or NASM, and cover RSA key generation, which `ring` does not.

- **One release line:** all must come from one release line that shares the same `rand_core`, `digest` and `signature` versions. Task 1.1 picks the line and records the versions in `Cargo.toml` as workspace dependencies.
- **SHA-1 and SHA-384:** RustCrypto supplies these. `rune-sha` lacks them, so one family is used for every hash.
- **Wiping:** secret types come from the same crates with `zeroize`, so private keys are wiped when dropped.

**The `rsa` timing advisory.** RUSTSEC-2023-0071 ("Marvin") reported that `rsa` private-key operations leak timing. It is fixed from `rsa` 0.10.0, the version used here, and Swiss Tool never decrypts or signs with RSA in any case. `docs/security-advisories.md` records each crate's check; `cargo audit` passes with no ignores.

**Build speed.** RSA key generation in an unoptimised debug build takes many seconds for 4096 bits. Add `[profile.dev.package.<crate>] opt-level = 3` for `rsa`, `crypto-bigint`, `crypto-primes`, `primefield`, `p256`, `p384`, `curve25519-dalek`, `sha2` and `rqrr`, so tests and the dev app stay fast.

*Alternatives:*

- `ring`: verification only for RSA, with no RSA key generation.
- `aws-lc-rs`: needs a C toolchain and CMake on Windows.
- `jsonwebtoken`: wraps one of the above and reports failures without saying which key or why, which the signature result needs.

### 3. JWT: our own small JWS verifier

`jwt::parse` strips whitespace and a leading `Bearer ` and splits on dots:

- **Five parts:** gives the JWE error.
- **Any count other than three or five:** gives the count error.
- **Each part:** decodes with `swiss_core::base64::decode` in URL-safe mode, so error positions come from the existing mapper plus the part's offset in the token.
- **Header and payload:** parsed with `rune_json` into `Value`s that keep key order.

`jwt::verify(token, key) -> Outcome` matches the header's `alg` against the key in one table:

| `alg` | Key needed | Check |
|---|---|---|
| HS256, HS384, HS512 | secret bytes | HMAC with constant-time compare |
| RS256, RS384, RS512 | RSA | PKCS#1 v1.5 |
| PS256, PS384, PS512 | RSA | PSS, MGF1 with the same hash, salt length equal to the hash length (RFC 7518 §3.5) |
| ES256, ES384 | P-256, P-384 | ECDSA with a fixed-length `r‖s` signature (64 or 96 bytes, not DER) |
| EdDSA | Ed25519 | `verify_strict` |
| `none` | none | `Outcome::NotSigned` |

A wrong pairing returns `CantCheck { needs }`. Any other `alg` returns `CantCheck(Unsupported)`. A secret is only ever taken from the Secret input, never from public key text, which rules out algorithm-confusion attacks.

**Reading keys.** `jwt::key` reads the key text in this order:

1. PEM blocks: `PUBLIC KEY`, `RSA PUBLIC KEY` or `CERTIFICATE` (the key is taken from the certificate through the certificate parser).
2. Otherwise JSON: a JWK, or a JWK Set with a `keys` array.

Private JWK members (`d`, `p` and the rest) are ignored and never shown. An `oct` JWK pasted as a public key gives a Can't check that says to use Secret, which keeps the two inputs apart. JWK Set selection follows the spec: match on `kid`, or the only key when there is one and the token has no `kid`.

**The page.** The key is entered in a modal "Verification key" dialog built like search (`El::modal`, focus trapped, Esc closes). It holds:

- the Secret or Public key choice;
- for a secret, a hidden `TextInput` with Show and a Text, Base64 or Base64url choice;
- for a public key, a monospace `CodeEditor`;
- a live result line, so the user sees the result without closing the dialog.

The canvas drew only a "Change key" button, so this dialog follows `docs/ui-rules.md` and is added to the scenes for your review.

### 4. Time: UTC and an injectable clock

The JWT notes and banner, and the certificate status, depend on "now". `clock.rs` gives `State` a `Clock`:

- **In the app:** the real time from `Tx::unix_ms`.
- **In tests and scenes:** fixed at 17 Dec 2026, 18:30 UTC, the moment the canvas JWT screen assumes. (The canvas certificate screen assumes a day later, so the certificate scene reads "in 42 days" where the canvas says 41.)

The JWT page asks for a frame every 30 seconds while a token with time claims is shown, using the same timer pattern as the Copied state, so relative times stay current. All dates are UTC and labelled as such where the design shows a full date.

*Alternative:* local time through Windows APIs. Rejected for now: it needs time-zone code that the Date and timestamp tool will bring in step 5, and UTC is what token and certificate tooling usually show.

### 5. Certificates: `x509-parser` and `p12-keystore`

**Parsing.** `x509-parser` parses certificates and decodes the common extensions:

- key usage, extended key usage, basic constraints, subject and authority key identifiers;
- alternative names, CRL distribution points, authority information access and certificate policies.

It also has an OID registry for names. Unknown extensions fall back to their numeric OID and hex value.

**PKCS#12.** `p12-keystore` opens `.pfx` and `.p12` files, checks the MAC, and supports PBES2 with AES as well as the older PBE schemes. Task 1.2 confirms it opens `openssl pkcs12 -export -legacy` output (3DES keys, 40-bit RC2 certificates). If not, see Risks.

**Opening** (`certificate::open(bytes, password: Option<&str>)`):

1. **Detect the format:** text containing `-----BEGIN` is PEM. Otherwise try DER as a certificate, then as a PKCS#12 `PFX`. Otherwise give the "not a certificate" error.
2. **Passwords:** for PKCS#12, try the empty password first. On a MAC or decryption failure, return `NeedsPassword`, and on a second failure `WrongPassword`.
3. **Private keys:** private key bags and `PRIVATE KEY` PEM blocks only set `has_private_key`. Their bytes are dropped (zeroized) inside `open` and never reach the page.

**Chain** (`certificate::chain`):

1. Index the certificates by subject DER.
2. The end certificate is one that issues no other.
3. Walk issuer links up to a self-signed root or a missing issuer, guarding against loops.
4. Present the list from root to end. Certificates left over follow in source order.

**Details** (`certificate::details`) produces only strings, so the page lays text out:

- distinguished names with the most specific part first (RFC 4514 order);
- dates in UTC, and the status from `when`;
- the serial number and fingerprints as colon-separated upper-case hex (`sha1` and `sha2` over the DER);
- the one-line extension summary: the first extended key usage name, then the CA flag, then "N more".

**Password dialog.** It uses the same modal pattern as decision 3. The password lives in a `Zeroizing<String>` that is cleared when the dialog closes, whatever the result. Opening a large file runs on a worker through `Latest`, with the working state from Base64.

*Alternative:* `x509-cert` (RustCrypto). It is a cleaner type model, but it has no display helpers for extensions or an OID name registry, which we would have to write ourselves.

### 6. Secret copies and the Settings choice

`ClearAfter { TenSeconds, ThirtySeconds, TwoMinutes, Never }` is saved as `clear_secrets_after` (`"10s"`, `"30s"`, `"2m"`, `"never"`) at prefs version 1. A missing or unknown value loads as 30 seconds, so files from step 3 need no migration.

`secrets::copy_secret(tx, text, setting)` calls `Tx::copy_secret` with the chosen delay and returns the `SecretCopy` handle, which the page keeps to show Copied. For Never, Rune needs a delay. Task 3.1 checks whether `copy_secret` accepts a very long duration without overflow (one year is enough). If not, it checks whether a secret `ClipboardOffer` without expiry exists. Copy for a public key, a token or a fingerprint stays an ordinary `copy_then`.

The Settings row is a `Select` like Theme, in the Privacy and security group, above the offline statement, as on the canvas.

### 7. Key generation off the UI thread

Generation runs through `Latest` with the options as input, for every type. The work is quick except RSA, and one path keeps the code simple.

- **Results:** a `KeyPair` holds the private key object (zeroized on drop), its public key, the type and the time made. Changing Format re-exports from the held key without generating again.
- **Export formats:**
  - PEM through `pkcs8`'s `EncodePrivateKey` and `EncodePublicKey`.
  - OpenSSH through `ssh-key` (`PrivateKey::to_openssh` with LF line endings and an empty comment, `PublicKey::to_openssh`).
  - JWK written with `rune_json`, Base64url without padding from `rune-base64`, and a `kid` that is the RFC 7638 thumbprint (SHA-256 over the required members in lexicographic order).
- **Secrets:** random bytes from `OsRng`, as lower-case hex or standard padded Base64 (`swiss_core::base64::encode`).
- **Hidden text:** the private text is formatted only when revealed, copied or saved, and is held in `Zeroizing<String>`. While hidden, the card renders fixed placeholder dots, so no part of the key enters the element tree.
- **Leaving the page:** `State::go_at` sets the key generator's `revealed` to false whenever the page changes.

*Alternative:* `ssh-key` for every format. Rejected: it has no PKCS#8 or JWK output.

### 8. QR codes: `qrcode` to make, `rqrr` to read

**Making.** `qr::make(text, level)` uses `qrcode` with the chosen `EcLevel` and automatic version and segment choice, and returns the module matrix.

- **Too long:** when the content does not fit, it tries lower levels to find one that fits and reports the byte limits for version 40 (L 2953, M 2331, Q 1663, H 1273).
- **PNG pixels:** `qr::raster(matrix, size, margin)` gives an exact `size × size` greyscale buffer. The module scale is `floor(size / (modules + 2 × margin))`, and the leftover pixels are split equally into the light border. With margin None, those leftover pixels are the only light edge.
- **SVG:** `qr::svg` writes a `viewBox` in modules, one `path` of the dark modules, `shape-rendering="crispEdges"`, and `width` and `height` set to the size.
- **PNG files:** written with `rune-image`'s `encode_png_rgba8` if `rune` exposes it, otherwise with the `png` crate (task 1.3 decides).
- **Copy image:** loads that PNG into an `Image` through the page's `ImageCache` and calls `copy_image_then`.

**Reading.** The page decodes the image with `ImageCache`, waits and reads the pixels with `to_rgba` on a worker, converts them to greyscale, and scales them down so the longest side is at most 2,000 pixels. `qr::read` runs `rqrr` and returns every grid that decodes. Grids that were found but could not be decoded count as "no code found".

- **Pasted images:** the Read page root has `on_paste_content`, so `Ctrl+V` anywhere on the page outside a text field brings in the clipboard PNG. The Paste image button calls `Tx::request_paste`, which is routed to that hook. Task 7.5 checks this routing headlessly, and task 9.3 in the real app.
- **Making:** runs synchronously, because the largest code takes well under a frame.

### 9. Layout and scenes

Each page follows its canvas screen. The rules for narrow windows follow Base64: below 720 points of content width, side-by-side cards stack and the page scrolls.

- **JWT:** token card; banner; Header (252 points) beside Payload; signature card.
- **Certificate viewer:** button row; file summary; Chain list beside Details.
- **Key generator:** Options card beside the Public key and Private key cards; the note at the bottom.
- **QR Make:** Content and options beside Preview. **QR Read:** image beside results.

Scenes are added for comparison with the canvas, each rendered in light and dark:

- jwt-empty, jwt-expired (the canvas example), jwt-verified, jwt-error and jwt-key-dialog;
- cert-empty, cert-chain (the canvas example), cert-password, cert-wrong-password and cert-extensions;
- keys-empty, keys-rsa (the canvas example), keys-revealed, keys-generating and keys-secret;
- qr-make (the canvas example), qr-too-long, qr-read-empty and qr-read-result;
- settings, which now has the new row.

### 10. Test fixtures made by script

`scripts/make-fixtures.ps1` uses OpenSSL and `ssh-keygen` to create test-only material in `crates/swiss-core/tests/fixtures/`:

- RSA, EC and Ed25519 key pairs, and JWK Sets;
- a three-certificate chain with long validity;
- `.pfx` files with current and `-legacy` encryption, with and without a password;
- PEM with a private key block;
- signed tokens for every algorithm, made with OpenSSL `dgst` and `pkeyutl` and assembled by the script.

The fixtures are committed so the tests do not need OpenSSL. The script is committed so they can be made again. Every file name and PEM comment marks them as test keys.

The design's example token has a placeholder signature. The `jwt-verified` scene therefore uses a fixture token with the same claims, signed by the fixture RSA key. Published vectors (RFC 7515 A.1 to A.4, RFC 8037 A.4, RFC 7638 §3.1) are embedded in the unit tests.

The acceptance checks in the specs (`openssl pkey -check`, `ssh-keygen -y`, fingerprints against `openssl x509 -fingerprint`) run as tests marked `#[ignore]` that need OpenSSL on `PATH`. Task 9.1 runs them on this PC.

## Risks / Trade-offs

- **[`p12-keystore` may not open `-legacy` files that use 40-bit RC2]** → First fallback: decrypt the certificate bag ourselves with the RustCrypto `rc2` and `cbc` crates and PKCS#12 key derivation, using `p12-keystore` for the rest. Second fallback: the older `pkcs12` crate. The choice is recorded in task 1.2.
- **[Rune may not accept a very long `copy_secret` delay for Never]** → Use a secret offer without expiry if one exists. Otherwise Never copies as an ordinary copy that clipboard history may keep, and the Settings description says so. Task 3.1 records which.
- **[Pasted images may not reach the page hook from the Paste image button]** → If `request_paste` does not deliver the image, the button reads the clipboard with `read_clipboard` and, if the image is missing there too, shows a note asking for `Ctrl+V`. Task 7.5 records the result.
- **[The QR preview and copied image use the app's image path]** → Codes are always dark on light (decision 8). The preview is drawn with `SurfaceFit::Fit` and nearest-neighbour sampling if Rune offers it, so modules stay sharp. Otherwise it is drawn at whole-number scale.
- **[RSA 4096 generation is slow in debug builds]** → Optimised dev profiles for the crypto crates (decision 2), and generation always runs on a worker.
- **[Many new crates]** → Each is checked for advisories before adoption (task group 1), and only the features in use are enabled.
- **[Dates in UTC may surprise users who expect local time]** → The full dates are labelled UTC, the relative times are zone-free, and `docs/v1-features.md` notes it.

## Migration Plan

- **Settings file:** gains `clear_secrets_after` without changing `version: 1`. Older files load with the 30-second default, and newer files read by an older build ignore the key.
- **Rollback:** reverting the change restores the placeholder pages.
