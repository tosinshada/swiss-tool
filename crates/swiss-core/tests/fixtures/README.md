# Test fixtures

Made by `scripts/make-fixtures.ps1`. Every key, certificate, `.pfx` file and token here is a
**test fixture**, committed on purpose. Never use any of them for anything real.

- `.pfx` passwords: `test-password` (`current-test.pfx`, `legacy-test.pfx`) and empty (`empty-password-test.pfx`).
- HMAC secret for the `hs*` tokens: `tokens/hs-secret-test.txt`.
- `certs/fingerprints-test.txt` holds OpenSSL's own SHA-256 and SHA-1 fingerprints.

## `json/`

The `y_` (must parse) and `n_` (must be rejected) cases from `test_parsing/` in
[JSONTestSuite](https://github.com/nst/JSONTestSuite) by Nicolas Seriot, commit
`1ef36fa01286573e846ac449e8683f8833c5b26a`, under the MIT licence in `json/LICENSE`. The JSON
formatter's parser is checked against every one. They are byte-for-byte copies: some are not
valid UTF-8 or contain bare carriage returns on purpose, so `.gitattributes` keeps Git from
changing them.

## XML

There are no XML files here. The W3C XML Conformance Test Suite was not downloaded; equivalent
well-formed and not-well-formed cases are written out in the tests of `src/xml.rs`, so there is
no third-party licence to carry.
