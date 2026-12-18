# RFC examples

Published test vectors, copied from the RFC texts:

- `rfc7515-a1` to `rfc7515-a4`: RFC 7515 (JSON Web Signature), appendix A.1 (HS256), A.2 (RS256), A.3 (ES256) and A.4 (ES512). Each has the compact token and the JWK from the appendix. The JWKs include the private members the RFC publishes; the app ignores them.
- `rfc8037-a4.jwt` and `rfc8037-a2.jwk.json`: RFC 8037 appendix A.4 (EdDSA with Ed25519) and its public key from A.2.

These keys are public examples. Never use them for anything real.
- `rfc7638-3.1.n.txt`: the modulus `n` of the RFC 7638 section 3.1 example key, whose thumbprint is `NzbLsXh8uDCcd-6MNwXF4W_7noWXFZAfHkxZsRGC9Xs`.
