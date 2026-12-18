# Spec Delta

## ADDED Requirements

### Requirement: Clear copied secrets
The Settings page SHALL offer "Clear copied secrets", with the description "Empty the clipboard after you copy a private key, password or secret", and the choices After 10 seconds, After 30 seconds, After 2 minutes and Never. The default SHALL be After 30 seconds. The choice SHALL apply at once to every later copy of private material in any tool, and SHALL be kept between runs. With a time chosen, the clipboard SHALL be emptied that long after the copy if it still holds the copied secret. With Never, the copy SHALL still be kept out of clipboard history, and SHALL NOT be cleared automatically.

#### Scenario: Default
- **WHEN** the app starts for the first time
- **THEN** "Clear copied secrets" shows After 30 seconds

#### Scenario: Choice applies at once
- **WHEN** the user chooses After 10 seconds and then copies a private key in the key generator
- **THEN** 10 seconds later the clipboard no longer holds the key

#### Scenario: Never
- **WHEN** the user chooses Never and copies a secret
- **THEN** the secret stays on the clipboard until something else replaces it

#### Scenario: Survives restart
- **WHEN** the user chooses After 2 minutes, closes the app and opens it again
- **THEN** "Clear copied secrets" shows After 2 minutes

## MODIFIED Requirements

### Requirement: Settings page content
The Settings page SHALL show, in two groups: under "Appearance and behaviour", the Theme choice and the search shortcut (`Ctrl+K`, shown but not changeable in this version); under "Privacy and security", the "Clear copied secrets" choice, a statement that the app works offline and a "Recent tools" row with a Clear history action. The page SHALL end with the app's name and version.

#### Scenario: Page layout
- **WHEN** the user opens Settings
- **THEN** the page shows the Theme choice, the search shortcut, the Clear copied secrets choice, the offline statement, the Clear history action and `Swiss Tool 0.1.0`

### Requirement: What the app saves
The app SHALL save, per Windows user, only: the theme setting, the "Clear copied secrets" setting, the favourite tools, the recent tools (tool identifier and time opened), which sidebar groups are open, the sidebar width, and the window size, position and maximised state. Changes SHALL be saved without the user taking any action and SHALL survive a restart.

#### Scenario: Favourites survive restart
- **WHEN** the user adds Base64 to favourites, closes the app and opens it again
- **THEN** Base64 is still a favourite

#### Scenario: Window placement restored
- **WHEN** the user moves and resizes the window, closes the app and opens it again
- **THEN** the window opens at the same size and position

#### Scenario: Window would be off screen
- **WHEN** the saved position is no longer on any connected display
- **THEN** the window opens at its saved size, centred on the primary display

#### Scenario: Settings file from step 3
- **WHEN** the app starts with a settings file saved before this change, which has no "Clear copied secrets" value
- **THEN** the app keeps the saved theme, favourites and recent tools, and uses After 30 seconds

### Requirement: What the app never saves
The app SHALL NOT write tool inputs, tool outputs, clipboard contents, file contents or file paths to disk, except when the user saves an output with a Save action. In particular it SHALL NOT write tokens, keys, secrets, certificate contents, `.pfx` passwords or QR content. Tool inputs SHALL be kept in memory only while the app is open, and passwords only until the file they open has been read.

#### Scenario: Inputs gone after restart
- **WHEN** the user types text into Base64, closes the app and opens it again
- **THEN** the Base64 input is empty, and the saved settings file contains no part of that text

#### Scenario: Secrets never saved
- **WHEN** the user decodes a token with a secret in JWT, opens a `.pfx` with a password, and generates a key, then closes the app
- **THEN** the saved settings file contains no part of the token, the secret, the password or the key
