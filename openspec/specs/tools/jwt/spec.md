# tools/jwt Specification

## Purpose

The JWT tool decodes JSON Web Tokens offline, shows their header and claims with readable dates and validity warnings, and checks their signatures with a shared secret or a public key. It also creates tokens from claims and signs them with a secret or a private key, which is kept in memory only.

## Requirements

### Requirement: Token input
In Decode, the JWT page SHALL have one token field with Paste and Clear actions in the page header and a Copy action on the token card. The tool SHALL ignore spaces, tabs and line breaks anywhere in the token, a leading `Bearer ` (in any letter case), and matching double quotes, single quotes or backticks around the token, including escaped double quotes (`\"`). Results SHALL update as the user types, without a separate Decode action. The token field SHALL show the three parts in different colours, and its status line SHALL give the token's length and number of parts (for example `671 characters · 3 parts`). Paste SHALL read the clipboard only when the user chooses it.

#### Scenario: Paste a token
- **WHEN** the clipboard holds a valid token and the user chooses Paste
- **THEN** the token field holds the token and the header, payload and signature result appear

#### Scenario: Bearer prefix and line breaks
- **WHEN** the input is `Bearer ` followed by a valid token split over three lines
- **THEN** the token decodes as if it had been pasted on one line without the prefix

#### Scenario: Quoted token
- **WHEN** the input is a valid token inside double quotes, as copied from a log or a JSON file
- **THEN** the token decodes as if it had been pasted without the quotes

#### Scenario: Clear
- **WHEN** the user chooses Clear
- **THEN** the token field, header, payload, banner and signature result are empty and the empty state is shown

#### Scenario: Copy token
- **WHEN** the user chooses Copy on the token card
- **THEN** the clipboard holds the token as it was entered, and the button confirms with Copied for about two seconds

### Requirement: Header and payload display
The tool SHALL decode the first two parts as Base64url JSON objects and show the header and payload as indented, syntax-highlighted JSON, keeping the token's own key order. The header card SHALL show the algorithm and type beside its heading (for example `RS256 · JWT`). The payload card SHALL show the number of claims beside its heading (for example `9 claims`). Each card SHALL offer Copy for its JSON.

#### Scenario: Decode the design's example token
- **WHEN** the token's header is `{"alg":"RS256","typ":"JWT","kid":"2026-11-signing"}`
- **THEN** the header card shows that JSON indented over five lines, with `RS256 · JWT` beside the heading

#### Scenario: Key order kept
- **WHEN** the payload's keys are in the order `iss`, `sub`, `aud`, `iat`
- **THEN** the payload card lists them in that order

#### Scenario: Copy payload
- **WHEN** the user chooses Copy on the payload card
- **THEN** the clipboard holds the payload as indented JSON

### Requirement: Dates in claims
For the `iat`, `nbf` and `exp` claims, when the value is a number, the payload card SHALL show beside the claim its date and time in UTC and how long ago or how far ahead it is (for example `17 Dec, 08:30 · 10 hours ago`). The year SHALL be added when it is not the current year. Fractional seconds SHALL be accepted. A date claim that is not a number SHALL be shown as it is, with a note that it should be a number of seconds. Relative times SHALL stay current while the page is open, updating at least once a minute.

#### Scenario: Issued-at annotation
- **WHEN** `iat` is `1797496200` and the time now is 17 Dec 2026, 18:30 UTC
- **THEN** the note beside `iat` reads `17 Dec, 08:30 · 10 hours ago`

#### Scenario: Date claim as text
- **WHEN** `exp` is the string `"2026-12-17"`
- **THEN** the value is shown as written and the note says `exp` should be a number of seconds, and no expiry banner is shown

#### Scenario: Time moves on
- **WHEN** the page has been open for two minutes with a token that expires in one minute
- **THEN** the expiry note and banner have changed to say the token has expired, without the user editing the token

### Requirement: Validity banner
When `exp` is in the past, the tool SHALL show an Expired banner above the header and payload that says how long ago and at what UTC date and time the token expired (for example "This token expired 9 hours ago, at 17 Dec 2026, 09:30:00 UTC."), and SHALL mark the `exp` note as expired. When `nbf` is in the future, the tool SHALL show a Not valid yet banner with the time it becomes valid. When neither applies, no banner SHALL be shown. Expiry SHALL NOT change the signature result.

#### Scenario: Expired token
- **WHEN** `exp` is `1797499800` and the time now is 17 Dec 2026, 18:30 UTC
- **THEN** the banner reads that the token expired 9 hours ago, at 17 Dec 2026, 09:30:00 UTC, and the note beside `exp` reads `Expired 9 hours ago` in the error colour

#### Scenario: Not valid yet
- **WHEN** `nbf` is two hours after the time now
- **THEN** a Not valid yet banner says the token becomes valid in 2 hours and gives the UTC date and time

#### Scenario: Current token
- **WHEN** `exp` is in the future and `nbf` is in the past
- **THEN** no banner is shown and the note beside `exp` says when it expires, such as `Expires in 3 hours`

### Requirement: Decode errors
When the input is not a token the tool can decode, it SHALL keep the input unchanged, show a short explanation beside the token field, and show no header, payload or signature result. The explanation SHALL say which part is wrong and why. Text with one part or with four SHALL be explained as the wrong number of parts; a token with two parts SHALL be decoded, as a token with no signature. A token with five parts SHALL be explained as an encrypted token (JWE), which v1 cannot decode.

#### Scenario: Wrong number of parts
- **WHEN** the input has four parts separated by three dots
- **THEN** the error says a token has three parts separated by dots and this input has four

#### Scenario: Bad Base64url
- **WHEN** the payload part contains `*`
- **THEN** the error says the payload is not valid Base64url and names the character and its position within the token

#### Scenario: Payload not JSON
- **WHEN** the payload part decodes to bytes that are not a JSON object
- **THEN** the error says the payload is not a JSON object

#### Scenario: Encrypted token
- **WHEN** the input has five parts
- **THEN** the error says this is an encrypted token (JWE) and the tool decodes only signed tokens

#### Scenario: Error clears when fixed
- **WHEN** the user corrects the input so it is a valid token
- **THEN** the error disappears and the results appear without any other action

### Requirement: Signature result
The signature card SHALL always show one of these results for a decoded token, with an icon and a one-line explanation:
- **Signature verified**, naming the algorithm and the key used (for example "RS256, checked with the public key for 2026-11-signing (RSA 2048-bit)").
- **Signature does not match**, naming the algorithm and the key used.
- **Not checked**, when no key or secret has been given, with an Add key action.
- **Can't check**, when the key does not suit the token's algorithm or the algorithm is not supported, saying why.
- **No signature**, when the token has no signature part or an empty one and its `alg` is not `none`, saying that the claims can be read but not trusted.
- **Not signed**, when the header's `alg` is `none`, warning that anyone could have written the token.
The result SHALL update as soon as the token or the key changes.

#### Scenario: No key yet
- **WHEN** a token is decoded and no key has been given
- **THEN** the signature card says Not checked and offers Add key

#### Scenario: Unsigned token
- **WHEN** the header's `alg` is `none`
- **THEN** the signature card says Not signed, warns that anyone could have written the token, and offers no key entry

#### Scenario: Signature missing
- **WHEN** the input is the header and payload of an RS256 token, with or without a dot after them
- **THEN** the header and claims are shown and the signature card says No signature, with no key entry

#### Scenario: Tampered payload
- **WHEN** a token verifies with a key, and the user then changes one character of the payload
- **THEN** the signature card says Signature does not match

### Requirement: Supported algorithms
The tool SHALL verify signatures for HS256, HS384, HS512, RS256, RS384, RS512, PS256, PS384, PS512, ES256, ES384 and EdDSA with Ed25519 keys. Any other `alg` SHALL give Can't check, naming the algorithm as not supported.

#### Scenario: Published HS256 example
- **WHEN** the token and key are the HS256 example from RFC 7515 appendix A.1
- **THEN** the signature card says Signature verified

#### Scenario: Published RS256 example
- **WHEN** the token and key are the RS256 example from RFC 7515 appendix A.2
- **THEN** the signature card says Signature verified

#### Scenario: Unsupported algorithm
- **WHEN** the header's `alg` is `ES512`
- **THEN** the signature card says Can't check, because ES512 is not supported in this version

### Requirement: Key entry
The signature card SHALL offer a choice between Secret and Public key, and a key action (Add key, or Change key once one is set) that opens a key panel. For Secret, the panel SHALL take the secret as text or as Base64 or Base64url, with the text hidden by default and a Show control. For Public key, the panel SHALL accept a PEM public key (SPKI or PKCS#1 RSA), a PEM certificate (using its public key), a single JWK, or a JWK Set. With a JWK Set, the tool SHALL use the key whose `kid` matches the token's header, or the only key when the set has one key and the token has no `kid`. The key SHALL be kept in memory only while the app is open, and SHALL NOT be written to disk. Choosing Secret or Public key SHALL default to the family the token's `alg` needs.

#### Scenario: Secret as text
- **WHEN** the token is HS256 and the user enters its secret as text
- **THEN** the signature card says Signature verified, and the secret stays hidden in the panel until Show is chosen

#### Scenario: Secret as Base64
- **WHEN** the token's secret is a random 32-byte value and the user enters its Base64url form with the Base64 option chosen
- **THEN** the signature card says Signature verified

#### Scenario: Public key from a certificate
- **WHEN** the token is RS256 and the user pastes the PEM certificate that holds the signing key
- **THEN** the signature card says Signature verified and names the key as RSA with its size

#### Scenario: JWK Set chosen by kid
- **WHEN** the user pastes a JWK Set of three keys and one has the token's `kid`
- **THEN** that key is used and the result names its `kid`

#### Scenario: No key in the set matches
- **WHEN** no key in the pasted JWK Set has the token's `kid`
- **THEN** the signature card says Can't check because the set has no key with that `kid`, and lists the `kid` values it does have

#### Scenario: Key not readable
- **WHEN** the pasted public key is not PEM, a certificate or JWK
- **THEN** the panel explains which formats it accepts and the signature card says Not checked

#### Scenario: Key kept while the app is open
- **WHEN** the user enters a key, opens another tool and returns to JWT
- **THEN** the key is still set

### Requirement: Key must suit the algorithm
The tool SHALL only verify an HS token with a secret, an RS or PS token with an RSA public key, an ES256 token with a P-256 key, an ES384 token with a P-384 key, and an EdDSA token with an Ed25519 key. It SHALL NOT use public key text as an HMAC secret. Any other pairing SHALL give Can't check, saying what kind of key the token needs.

#### Scenario: Public key offered for an HS token
- **WHEN** the token is HS256 and the user chooses Public key and pastes an RSA public key
- **THEN** the signature card says Can't check because HS256 needs a shared secret, and never reports Signature verified

#### Scenario: Curve mismatch
- **WHEN** the token is ES256 and the key is a P-384 key
- **THEN** the signature card says Can't check because ES256 needs a P-256 key

### Requirement: Empty state and keyboard use
With no token, the page SHALL show a short hint, such as "Paste a token to decode it", and the key controls SHALL stay available. Every control SHALL be reachable with the keyboard, SHALL have a visible focus indicator and an accessible label, and the banner, errors and signature result SHALL be announced to screen readers when they change.

#### Scenario: Empty page
- **WHEN** the user opens JWT for the first time since the app started
- **THEN** the token field is empty, a hint says to paste a token, and no banner or error is shown

#### Scenario: Keyboard only
- **WHEN** a keyboard user tabs to the token field, types a token, tabs to the key action, enters a secret and closes the panel
- **THEN** the signature result is announced and every control passed had a label in the element tree

### Requirement: Decode and Create modes
The JWT page SHALL offer a choice of Decode and Create, and SHALL open with Decode the first time it is opened in a run. Each mode SHALL keep its own input and key while the app stays open.

#### Scenario: Switch and return
- **WHEN** the user decodes a token, switches to Create and then back to Decode
- **THEN** the decoded token and its result are still shown

### Requirement: Claims and header for a new token
Create SHALL have a Payload editor for the claims as JSON, an Algorithm choice of the 12 algorithms the tool verifies, a Type field that starts as `JWT`, and an optional Key ID field. It SHALL open with HS256 and an empty payload. The token's header SHALL hold `alg`, then `typ` and `kid` when they are not empty. The payload SHALL be a JSON object, checked as in the JSON formatter with the line and column of any error; its key order, numbers and strings SHALL go into the token as written, without the whitespace outside strings. A key that appears more than once in the payload SHALL be an error. `alg` `none` SHALL NOT be offered.

#### Scenario: Payload not an object
- **WHEN** the payload is `[1, 2]`
- **THEN** an error says the claims must be a JSON object, and no token is shown

#### Scenario: Key ID
- **WHEN** the algorithm is RS256 and Key ID is `2026-12-test`
- **THEN** the token's header is `{"alg":"RS256","typ":"JWT","kid":"2026-12-test"}`

### Requirement: Times for a new token
Create SHALL offer an Expires after choice of 15 minutes, 1 hour, 1 day and 30 days, starting at 1 hour, and a Set times button. Set times SHALL set `iat` to the time now and `exp` to that time plus the choice, both in whole seconds, replacing those claims where they are or adding them at the end, and leaving every other claim as it is. Date claims SHALL have the same notes as in Decode. A payload with no `exp` SHALL get a note that the token never expires.

#### Scenario: Set times
- **WHEN** the payload is `{"sub": "test"}`, the time now is 17 Dec 2026, 18:30 UTC, the choice is 1 hour and the user chooses Set times
- **THEN** the payload holds `sub`, then `iat` 1797532200, then `exp` 1797535800

### Requirement: Signing key
Create SHALL take a signing key that suits the algorithm: a secret for HS algorithms, as text, Base64 or Base64url; and a private key for the others, as PEM (PKCS#8, PKCS#1 for RSA, SEC1 for EC, or OpenSSH) or as a private JWK. The key SHALL be hidden by default, with a Show control, and SHALL be hidden again when the user leaves the page. It SHALL be kept in memory only while the app is open, SHALL NOT be written to disk, and SHALL NOT appear in the element tree while hidden. The page SHALL describe the key that was read (for example "RSA 2048-bit private key") without showing any part of it. A public key, a password-protected key, or a key of the wrong kind or curve SHALL give an error saying what the algorithm needs, and no token.

#### Scenario: Private key read
- **WHEN** the algorithm is ES256 and the user pastes a P-256 private key in PEM
- **THEN** the page describes it as a P-256 private key, its text is hidden, and the signed token appears

#### Scenario: Public key given
- **WHEN** the algorithm is RS256 and the user pastes a public key
- **THEN** an error says that signing needs the private key

#### Scenario: Password-protected key
- **WHEN** the user pastes a PEM block labelled `ENCRYPTED PRIVATE KEY`
- **THEN** an error says that password-protected keys can't be used and the key must be decrypted first

#### Scenario: Wrong curve
- **WHEN** the algorithm is ES256 and the user pastes a P-384 private key
- **THEN** an error says ES256 needs a P-256 key

#### Scenario: Key never saved
- **WHEN** the user signs a token and closes the app
- **THEN** no part of the key, the claims or the token is in the saved settings file

### Requirement: Signed token
When the payload and key are both usable, Create SHALL show the signed token in compact form, with its three parts in different colours, and update it as the user types. It SHALL offer Copy, and Open in Decode, which SHALL switch to Decode with the token in its input and leave Decode's own key as it was. While something is missing, the output SHALL say what: "Add claims and a key to create a token". Every token made SHALL verify with the matching secret or public key.

#### Scenario: Known HS256 token
- **WHEN** the algorithm is HS256, the payload is `{"sub":"1234567890","name":"John Doe","iat":1516239022}` and the secret is the text `your-256-bit-secret`
- **THEN** the token is `eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.eyJzdWIiOiIxMjM0NTY3ODkwIiwibmFtZSI6IkpvaG4gRG9lIiwiaWF0IjoxNTE2MjM5MDIyfQ.SflKxwRJSMeKKF2QT4fwpMeJf36POk6yJV_adQssw5c`

#### Scenario: Every algorithm verifies
- **WHEN** a token is created with each of the 12 algorithms and opened in Decode with the matching secret or public key
- **THEN** the signature card says Signature verified each time

### Requirement: Weak keys
A secret shorter than the algorithm's hash (32, 48 or 64 bytes for HS256, HS384 and HS512), or an RSA key shorter than 2048 bits, SHALL give a warning that says the length it has and the length it should have. The token SHALL still be created when the key can sign, except with an RSA key under 1024 bits, which SHALL give an error because Decode cannot check its signature.

#### Scenario: Short secret
- **WHEN** the algorithm is HS256 and the secret is `your-256-bit-secret`
- **THEN** the token is shown with a warning that the secret is 19 bytes and HS256 needs at least 32
