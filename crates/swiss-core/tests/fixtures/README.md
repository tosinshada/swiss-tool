# Test fixtures

Made by `scripts/make-fixtures.ps1`. Every key, certificate, `.pfx` file and token here is a
**test fixture**, committed on purpose. Never use any of them for anything real.

- `.pfx` passwords: `test-password` (`current-test.pfx`, `legacy-test.pfx`) and empty (`empty-password-test.pfx`).
- HMAC secret for the `hs*` tokens: `tokens/hs-secret-test.txt`.
- `certs/fingerprints-test.txt` holds OpenSSL's own SHA-256 and SHA-1 fingerprints.
