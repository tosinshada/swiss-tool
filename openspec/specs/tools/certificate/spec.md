# tools/certificate Specification

## Purpose

The certificate viewer opens X.509 certificates offline, from pasted PEM, DER files and password-protected `.pfx` / `.p12` files, and shows the chain and each certificate's details and fingerprints. It never shows a private key and never saves a password.

## Requirements

### Requirement: Opening certificates
The certificate viewer SHALL open certificates in three ways: an Open file button (file picker), a Paste PEM button that reads PEM text from the clipboard only when chosen, and dropping a file onto the page. It SHALL accept PEM text with one or more `CERTIFICATE` blocks (with or without other text around them), DER files, and PKCS#12 files (`.pfx`, `.p12`). It SHALL decide the format from the content, not the file name. Files larger than 10 MB SHALL be refused with a short explanation, and the certificate already open SHALL stay in place.

#### Scenario: PEM chain from a file
- **WHEN** the user opens a `.pem` file holding three certificates
- **THEN** the chain lists all three and the details of the end certificate are shown

#### Scenario: Paste PEM
- **WHEN** the clipboard holds one PEM certificate and the user chooses Paste PEM
- **THEN** that certificate is shown, with "Pasted PEM" in place of a file name

#### Scenario: DER file with a misleading extension
- **WHEN** the user drops a DER certificate named `server.pem`
- **THEN** the certificate opens as DER

#### Scenario: More than one file dropped
- **WHEN** the user drops several files at once
- **THEN** the first file is opened and a note says only one file is used at a time

#### Scenario: Not a certificate
- **WHEN** the file or pasted text holds no certificate the viewer can read
- **THEN** a short explanation says which formats are accepted, and the certificate already open stays in place

#### Scenario: Clipboard holds no PEM
- **WHEN** the user chooses Paste PEM and the clipboard has no `CERTIFICATE` block
- **THEN** a note says there is no PEM certificate on the clipboard and nothing else changes

### Requirement: Password-protected files
When a PKCS#12 file needs a password, the viewer SHALL first try an empty password, and only when that fails SHALL ask for one in a dialog that names the file and says the password is used once to open it and is never saved. The dialog SHALL have a password field with a Show control, Open and Cancel. A wrong password SHALL keep the dialog open with a short "That password didn't open the file" message. Cancel SHALL close the dialog and leave the previous certificate in place. The viewer SHALL open files encrypted with older schemes (such as 3DES and 40-bit RC2 with SHA-1) and current ones (PBES2 with AES and PBKDF2). The password SHALL NOT be written to disk and SHALL be discarded from memory once the file has opened or the dialog has closed.

#### Scenario: Password needed
- **WHEN** the user opens `api.example.com.pfx`, which has a password
- **THEN** a dialog titled "Enter the password" names `api.example.com.pfx` and says the password is used once and never saved

#### Scenario: Correct password
- **WHEN** the user enters the right password and chooses Open
- **THEN** the dialog closes and the file's certificates are shown

#### Scenario: Wrong password
- **WHEN** the user enters a wrong password and chooses Open
- **THEN** the dialog stays open, says that password didn't open the file, and no certificate is shown from that file

#### Scenario: No password
- **WHEN** the user opens a `.pfx` file made with an empty password
- **THEN** the certificates are shown without a password dialog

#### Scenario: Older encryption
- **WHEN** the user opens a `.pfx` file made with `openssl pkcs12 -export -legacy` and the right password
- **THEN** the certificates are shown

#### Scenario: Current encryption
- **WHEN** the user opens a `.pfx` file made with current OpenSSL defaults (AES-256 and PBKDF2) and the right password
- **THEN** the certificates are shown

### Requirement: File summary
When a file or pasted PEM is open, a summary row SHALL show its name, size, the number of certificates (for example "chain of 3 certificates"), and, when the source contains a private key, that it includes a private key which is not shown. A Close action SHALL return the viewer to its empty state.

#### Scenario: PFX with a private key
- **WHEN** the user opens a `.pfx` file of 4.1 KB holding three certificates and a private key
- **THEN** the summary reads the file name and "4.1 KB · chain of 3 certificates · includes a private key, which is not shown"

#### Scenario: PEM with a private key block
- **WHEN** the pasted PEM holds a certificate and a `PRIVATE KEY` block
- **THEN** the summary says it includes a private key, which is not shown, and the key appears nowhere on the page

#### Scenario: Close
- **WHEN** the user chooses Close
- **THEN** the viewer shows its empty state and nothing of the closed file is shown

### Requirement: Chain
The viewer SHALL list the certificates as a chain from root to end certificate, ordering them by matching each certificate's issuer to another's subject. Certificates that do not fit the chain SHALL be listed after it in the order they appear in the source. Selecting a certificate in the list SHALL show its details. The end certificate SHALL be selected when the source opens. Self-signed certificates SHALL be marked as such.

#### Scenario: Chain order
- **WHEN** a file holds the end certificate, then its root, then its issuing CA
- **THEN** the chain lists the root, the issuing CA, then the end certificate, and the end certificate is selected

#### Scenario: Select another certificate
- **WHEN** the user selects the root in the chain
- **THEN** the details show the root, which is marked self-signed

### Requirement: Certificate details
For the selected certificate the viewer SHALL show:
- A status: Valid, with how long until expiry and the date ("Expires in 41 days, on 28 Jan 2027."); Expired, with how long ago and the date; or Not valid yet, with when it starts.
- Subject and Issuer as distinguished names, most specific part first (for example `CN=api.example.com, O=Example Ltd, C=GB`).
- Validity as start and end dates in UTC.
- Alternative names, listing each DNS name, IP address, email address and URI.
- Public key type and size or curve, and the signature algorithm (for example "RSA 2048-bit · signed with SHA-256 and RSA").
- Serial number as colon-separated hexadecimal.
- SHA-256 and SHA-1 fingerprints of the certificate's DER encoding, as colon-separated upper-case hexadecimal, each with its own Copy action.
- Extensions, summarised in one line with a Show all action that lists every extension with its name (or numeric identifier when the viewer does not know it), whether it is critical, and its value.

#### Scenario: Fingerprints
- **WHEN** a certificate is shown
- **THEN** its SHA-256 and SHA-1 fingerprints match `openssl x509 -fingerprint -sha256` and `-sha1` for the same file

#### Scenario: Copy a fingerprint
- **WHEN** the user chooses Copy beside SHA-256
- **THEN** the clipboard holds the colon-separated fingerprint and the button confirms with Copied

#### Scenario: Expired certificate
- **WHEN** the certificate's end date was 3 days ago
- **THEN** the status reads Expired, 3 days ago, with the date, in the error colour

#### Scenario: Extension summary
- **WHEN** the certificate has six extensions including extended key usage for server authentication and basic constraints that say it is not a CA
- **THEN** the summary reads "Server authentication · not a CA · 4 more" and Show all 6 lists all six

#### Scenario: Unknown extension
- **WHEN** the certificate has an extension the viewer does not know
- **THEN** Show all lists it by its numeric identifier with its criticality and its value in hexadecimal

#### Scenario: EC key
- **WHEN** the certificate has a P-256 public key signed with ECDSA and SHA-256
- **THEN** the key line reads "EC P-256 · signed with ECDSA and SHA-256"

### Requirement: The viewer does not judge trust
The viewer SHALL NOT check whether a certificate is trusted, revoked or correctly signed by its issuer, and SHALL NOT contact any server. Its status SHALL describe only the dates.

#### Scenario: Untrusted root
- **WHEN** the user opens a self-signed certificate that Windows does not trust
- **THEN** the viewer shows its details with a date status only, and makes no network request

### Requirement: Empty state, errors and keyboard use
With nothing open, the page SHALL show a drop area that names the accepted formats ("PEM, DER, CRT, CER, PFX and P12 files") beside the Open file and Paste PEM buttons. Errors SHALL be shown under the buttons and announced to screen readers. Every control, including the chain list and the password dialog, SHALL be reachable with the keyboard, SHALL show a visible focus indicator and SHALL have an accessible label. The password dialog SHALL trap focus while open and return it when it closes.

#### Scenario: Empty viewer
- **WHEN** the user opens the certificate viewer for the first time since the app started
- **THEN** the drop area, Open file and Paste PEM are shown and no error is shown

#### Scenario: Password dialog by keyboard
- **WHEN** the password dialog opens
- **THEN** focus is in the password field, Enter chooses Open, Esc chooses Cancel, and Tab never leaves the dialog
