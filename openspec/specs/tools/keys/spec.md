# tools/keys Specification

## Purpose

The key generator makes RSA, EC and Ed25519 key pairs and random secrets on this PC, exports them as PEM, OpenSSH or JWK, and keeps private material hidden until the user reveals it, copying it to the clipboard only for a limited time.

## Requirements

### Requirement: Options
The key generator SHALL offer three labelled choices and a Generate button:
- **Type:** RSA, EC, Ed25519 or Secret.
- **Size:** for RSA, 2048, 3072 or 4096 bits; for EC, P-256 or P-384; for Secret, 128, 256 or 512 bits; none for Ed25519, where the choice is hidden.
- **Format:** for key pairs, PEM (PKCS#8), OpenSSH or JWK; for Secret, Hex or Base64.
The page SHALL open with RSA, 3072 bits and PEM (PKCS#8) selected the first time it is opened in a run, and SHALL keep the last choices while the app stays open. Changing Type SHALL select that type's default size (3072 bits, P-256 or 256 bits) and keep the format where it applies.

#### Scenario: Defaults
- **WHEN** the user opens the key generator for the first time since the app started
- **THEN** RSA, 3072 bits and PEM (PKCS#8) are selected and no key is shown

#### Scenario: Ed25519 has no size
- **WHEN** the user selects Ed25519
- **THEN** the Size choice is hidden

#### Scenario: Secret formats
- **WHEN** the user selects Secret
- **THEN** Size offers 128, 256 and 512 bits and Format offers Hex and Base64

### Requirement: Generating
Keys and secrets SHALL be made only when the user chooses Generate, from the operating system's cryptographically secure random source. Each Generate SHALL make a new key. RSA keys SHALL be made in the background: the page SHALL show a Generating state, Generate SHALL be unavailable until it finishes, and the window SHALL keep responding. Changing Type or Size SHALL clear the shown key, because it no longer matches the options. Changing Format SHALL show the same key in the new format without making a new one.

#### Scenario: RSA 4096 in the background
- **WHEN** the user selects RSA and 4096 bits and chooses Generate
- **THEN** the page shows Generating, the window keeps responding, and the key appears when it is ready

#### Scenario: Each Generate is new
- **WHEN** the user chooses Generate twice for Ed25519
- **THEN** the two public keys differ

#### Scenario: Format change keeps the key
- **WHEN** an EC P-256 key has been generated in PEM and the user selects JWK
- **THEN** the public key shown is the same key in JWK form, with the same `x` and `y` values as the PEM key

#### Scenario: Size change clears the key
- **WHEN** an RSA 2048 key is shown and the user selects 4096 bits
- **THEN** no key is shown until the user chooses Generate

#### Scenario: Leaving while generating
- **WHEN** the user chooses Generate for RSA 4096, opens another tool, and returns after the key is ready
- **THEN** the key is shown

### Requirement: Export formats
Key pairs SHALL be shown as a Public key card and a Private key card in the selected format:
- **PEM (PKCS#8):** the public key as `-----BEGIN PUBLIC KEY-----` (SubjectPublicKeyInfo) and the private key as an unencrypted `-----BEGIN PRIVATE KEY-----` (PKCS#8).
- **OpenSSH:** the public key as one `authorized_keys` line (`ssh-rsa`, `ecdsa-sha2-nistp256`, `ecdsa-sha2-nistp384` or `ssh-ed25519`) and the private key as an unencrypted `-----BEGIN OPENSSH PRIVATE KEY-----`.
- **JWK:** the public key and the private key as JSON Web Keys (RFC 7517 and RFC 8037), each with a `kid` that is the key's RFC 7638 thumbprint.
The public key card SHALL say what the key is and when it was made (for example "RSA 3072 · made just now").

#### Scenario: PEM accepted by OpenSSL
- **WHEN** the user generates an RSA 2048 key in PEM and saves both halves
- **THEN** `openssl pkey -in private.pem -check` succeeds and `openssl pkey -in private.pem -pubout` prints the saved public key

#### Scenario: OpenSSH accepted by ssh-keygen
- **WHEN** the user generates an Ed25519 key in OpenSSH format and saves the private key
- **THEN** `ssh-keygen -y -f` on the saved file prints the shown public key line

#### Scenario: EC P-384 in OpenSSH
- **WHEN** the user generates an EC P-384 key in OpenSSH format
- **THEN** the public key line starts with `ecdsa-sha2-nistp384` and `ssh-keygen -l` accepts it as a 384-bit ECDSA key

#### Scenario: JWK thumbprint
- **WHEN** the user generates an Ed25519 key in JWK format
- **THEN** the public JWK has `kty` `OKP`, `crv` `Ed25519`, `x` and a `kid` equal to its RFC 7638 thumbprint, and the private JWK adds `d`

### Requirement: Secrets
For Secret, the page SHALL show one Secret card holding the random bytes as lower-case hexadecimal or as standard Base64 with padding, at the chosen size.

#### Scenario: 256-bit hex secret
- **WHEN** the user selects Secret, 256 bits and Hex and chooses Generate
- **THEN** the secret is 64 lower-case hexadecimal characters

#### Scenario: 256-bit Base64 secret
- **WHEN** the user selects Secret, 256 bits and Base64 and chooses Generate
- **THEN** the secret is 44 characters of standard Base64 ending in `=` that decodes to 32 bytes

### Requirement: Private material stays hidden
Private keys and secrets SHALL be hidden when they are made, showing "Hidden" and masked placeholder characters, with Reveal, Copy and Save actions. Reveal SHALL show the text and change to Hide. Private material SHALL be hidden again when the user leaves the page or makes a new key. Public keys SHALL always be shown.

#### Scenario: Hidden by default
- **WHEN** a key pair is generated
- **THEN** the public key is shown and the private key card says Hidden and shows no part of the key, in the window or the element tree

#### Scenario: Reveal and hide
- **WHEN** the user chooses Reveal and then Hide
- **THEN** the private key is shown and then hidden again

#### Scenario: Hidden again after leaving
- **WHEN** the private key is revealed and the user opens Home and returns
- **THEN** the private key is hidden

### Requirement: Copying private material
Copy for a private key or secret SHALL put it on the clipboard in a way that clipboard history and cloud clipboard exclude, and SHALL clear the clipboard after the time chosen in Settings under "Clear copied secrets", if the clipboard still holds it. Copy SHALL work without revealing the key. A note under the cards SHALL state the current time (for example "Copying puts the key on the clipboard for 30 seconds, then clears it. Nothing is written to disk unless you save."), or that it is not cleared when the setting is Never. Copy for a public key SHALL be an ordinary copy.

#### Scenario: Secret cleared after 30 seconds
- **WHEN** the setting is 30 seconds and the user copies the private key
- **THEN** the button confirms with Copied, and 30 seconds later the clipboard no longer holds the key

#### Scenario: Clipboard changed meanwhile
- **WHEN** the user copies the private key and then copies other text within 30 seconds
- **THEN** the other text is still on the clipboard after 30 seconds

#### Scenario: Setting changed
- **WHEN** the user sets "Clear copied secrets" to 2 minutes and returns to the key generator
- **THEN** the note says the key stays on the clipboard for 2 minutes

### Requirement: Saving keys
Save SHALL open a save dialog with a suggested file name and write exactly the text shown for that card's format. Suggested names SHALL be `id_rsa`, `id_ecdsa` or `id_ed25519` for OpenSSH private keys and the same name with `.pub` for their public keys, and otherwise `<type>-<size>-public` or `<type>-<size>-private` with `.pem` or `.json` (for example `rsa-3072-private.pem`, `ed25519-public.json`), and `secret.txt` for secrets. Cancelling SHALL write nothing. Nothing SHALL be written to disk except by Save.

#### Scenario: Save an OpenSSH private key
- **WHEN** the user saves the private half of an Ed25519 key in OpenSSH format
- **THEN** the dialog suggests `id_ed25519` and the file holds the shown private key text

#### Scenario: Save cancelled
- **WHEN** the user cancels the save dialog
- **THEN** nothing is written and the page is unchanged

### Requirement: Empty state and keyboard use
Before the first Generate, the output area SHALL show a short hint such as "Choose a type and select Generate". Every control SHALL be reachable with the keyboard in the order options, Generate, public key actions, private key actions, SHALL show a visible focus indicator and SHALL have an accessible label. The choice groups SHALL behave as radio groups, and the Generating state and the new key's arrival SHALL be announced to screen readers without reading out private material.

#### Scenario: Keyboard only
- **WHEN** a keyboard user selects Ed25519 and OpenSSH with the arrow keys and presses Enter on Generate
- **THEN** a key is generated, the announcement names the key type but not the private key, and every control passed had a label in the element tree
