# Spec Delta

## ADDED Requirements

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

## MODIFIED Requirements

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
