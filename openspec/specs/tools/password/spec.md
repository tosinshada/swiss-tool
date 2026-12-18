# tools/password Specification

## Purpose

The Password generator makes strong random passwords from the chosen length and character types, several at once, shows their strength, and copies them so they leave the clipboard on schedule.

## Requirements

### Requirement: Options
The Password generator page SHALL offer:
- **Length:** a whole number from 4 to 128, 20 by default, with a slider and a number field kept in step.
- **Characters:** switches for Upper case (`A`–`Z`), Lower case (`a`–`z`), Digits (`0`–`9`) and Symbols (`!#$%&()*+,-./:;<=>?@[]^_{|}~`), all on by default.
- **Avoid look-alikes:** a switch that removes `I`, `l`, `1`, `O`, `0` and `o`, off by default.
- **How many:** a whole number from 1 to 50, 5 by default.
The options SHALL be kept while the app stays open and SHALL NOT be saved. A length outside 4 to 128 or a count outside 1 to 50 SHALL be corrected to the nearest allowed value when the field loses focus. With every character type off, the page SHALL say "Choose at least one kind of character" and show no passwords.

#### Scenario: Defaults
- **WHEN** the user opens Password generator for the first time since the app started
- **THEN** the length is 20, all four character types are on, Avoid look-alikes is off, and 5 passwords are shown

#### Scenario: Nothing chosen
- **WHEN** the user turns off all four character types
- **THEN** the page says "Choose at least one kind of character" and Generate again is disabled

### Requirement: Generating
Passwords SHALL be made when the page opens, whenever an option changes, and when the user chooses Generate again. Each character SHALL be chosen uniformly from the OS's cryptographic random source, without bias. Each password SHALL contain at least one character from every chosen type, and only characters from the chosen types (less look-alikes when that switch is on).

#### Scenario: Every type present
- **WHEN** Upper case, Digits and Symbols are on, Lower case is off, and the length is 4
- **THEN** every password has 4 characters, with at least one upper-case letter, one digit and one symbol, and no lower-case letter

#### Scenario: Look-alikes avoided
- **WHEN** Avoid look-alikes is on
- **THEN** no password contains `I`, `l`, `1`, `O`, `0` or `o`

#### Scenario: Generate again
- **WHEN** the user chooses Generate again
- **THEN** a new set of passwords replaces the old one

### Requirement: Strength
The page SHALL show the strength of the current options as bits of entropy, the length times log2 of the number of characters allowed, rounded down, with a word: Weak below 50 bits, Fair from 50, Strong from 80, Very strong from 128.

#### Scenario: Default strength
- **WHEN** the options are the defaults (20 characters from 26 + 26 + 10 + 28 = 90 characters)
- **THEN** the strength reads "Very strong · 129 bits"

#### Scenario: Weak
- **WHEN** only Digits is on and the length is 8
- **THEN** the strength reads "Weak · 26 bits"

### Requirement: Shown, copied as secrets, and cleared on leaving
Passwords SHALL be shown in a monospace list as soon as they are made. Each SHALL have a Copy button, and a Copy all button SHALL copy them one per line. Every copy SHALL use the expiring secret copy, which keeps the text out of Windows clipboard history and clears it after the time chosen in Settings, and a note under the list SHALL say when the clipboard clears. When the user leaves the page, the passwords SHALL be dropped from memory; on returning, new passwords SHALL be made with the same options. Passwords SHALL never be saved to disk.

#### Scenario: Copy clears later
- **WHEN** Clear copied secrets is set to After 30 seconds and the user copies a password
- **THEN** the button reads "Copied", the note says the clipboard clears in 30 seconds, and the clipboard is cleared 30 seconds later if it still holds the password

#### Scenario: Leaving the page
- **WHEN** the user notes the first password, opens Home and returns to Password generator
- **THEN** a new set of passwords with the same options is shown, and the earlier first password is not among them
