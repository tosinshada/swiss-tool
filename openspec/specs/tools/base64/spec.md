# tools/base64 Specification

## Purpose

The Base64 tool encodes text and files to Base64 and decodes Base64 back to text, images or raw bytes, offline, with live results and clear errors.

## Requirements

### Requirement: Direction, alphabet and input controls
The Base64 page SHALL offer three labelled choices: direction (Encode or Decode), alphabet (Standard or URL-safe) and input (Text or File). The page SHALL open with Encode, Standard and Text selected the first time it is opened in a run, and SHALL keep the last choices while the app stays open.

#### Scenario: Default choices
- **WHEN** the user opens Base64 for the first time since the app started
- **THEN** Encode, Standard and Text are selected

#### Scenario: Choices kept while the app is open
- **WHEN** the user selects Decode and URL-safe, opens another page, and returns to Base64
- **THEN** Decode and URL-safe are still selected and the earlier input is still in place

### Requirement: Encode text
In Encode with Text input, the tool SHALL encode the UTF-8 bytes of the input. The Standard alphabet SHALL use `+` and `/` with `=` padding (RFC 4648 section 4). The URL-safe alphabet SHALL use `-` and `_` with no padding (RFC 4648 section 5).

#### Scenario: Standard encoding
- **WHEN** the input is `foobar` and the alphabet is Standard
- **THEN** the output is `Zm9vYmFy`

#### Scenario: Standard padding
- **WHEN** the input is `fo` and the alphabet is Standard
- **THEN** the output is `Zm8=`

#### Scenario: URL-safe without padding
- **WHEN** the input is the UTF-8 text `ü?>` and the alphabet is URL-safe
- **THEN** the output is `w7w_Pg` (Standard would give `w7w/Pg==`)

#### Scenario: Non-ASCII text
- **WHEN** the input is `héllo`
- **THEN** the output is the Base64 of its UTF-8 bytes, `aMOpbGxv` in Standard

### Requirement: Decode text
In Decode with Text input, the tool SHALL ignore spaces, tabs and line breaks anywhere in the input, SHALL accept input with or without `=` padding, and SHALL accept only the characters of the selected alphabet.

#### Scenario: Wrapped input
- **WHEN** the input is `Zm9v` and `YmFy` on two lines and the alphabet is Standard
- **THEN** the output is `foobar`

#### Scenario: Missing padding
- **WHEN** the input is `Zm8` and the alphabet is Standard
- **THEN** the output is `fo`

#### Scenario: URL-safe input
- **WHEN** the input contains `-` or `_` and the alphabet is URL-safe
- **THEN** the input decodes without error

### Requirement: Decode errors keep the input and explain the problem
When decoding fails, the tool SHALL leave the input unchanged, clear the output, and show a short explanation beside the input that names the first offending character and its position, or the length problem. When the input is valid in the other alphabet, the explanation SHALL say so and offer a one-click switch to that alphabet.

#### Scenario: Invalid character
- **WHEN** the input is `Zm9v$mFy` and the alphabet is Standard
- **THEN** the error says character 5, `$`, is not valid Base64, and the input text is unchanged

#### Scenario: Wrong alphabet
- **WHEN** the input is `-_8` and the alphabet is Standard
- **THEN** the error says the input looks like URL-safe Base64 and offers to switch, and choosing that option selects URL-safe and shows the decoded output

#### Scenario: Impossible length
- **WHEN** the input, ignoring whitespace and padding, has a length that leaves one character over after groups of four (for example `Zm9vY`)
- **THEN** the error says the input is incomplete or has one character too many

#### Scenario: Error clears when fixed
- **WHEN** the user corrects the input so it is valid
- **THEN** the error disappears and the output appears without any other action

### Requirement: Live results
The output SHALL update as the user types, changes a choice, or loads a file, without a separate Convert action. Work on inputs larger than 1 MB SHALL run in the background, show a working state, and keep the window responsive. When newer input arrives while older work is running, only the result for the newest input SHALL be shown.

#### Scenario: Typing updates the output
- **WHEN** the user types a character into the input
- **THEN** the output reflects the new input in the next frame for inputs up to 1 MB

#### Scenario: Large file
- **WHEN** the user loads a 20 MB file to encode
- **THEN** the output area shows a working state, the window keeps responding, and the result appears when the work finishes

#### Scenario: Stale result discarded
- **WHEN** the user loads a large file and then, before it finishes, clears the input
- **THEN** the output stays empty and the earlier result is never shown

### Requirement: Decoded output by content type
After decoding, the tool SHALL show the result according to its content. Valid UTF-8 text without control characters other than tab, carriage return and line feed SHALL be shown as text. PNG, JPEG, GIF and WebP images SHALL be shown as a preview with their format and pixel size. Any other bytes SHALL be described as binary data with their size and a hexadecimal view of the first 256 bytes. The status line under the output SHALL give the byte count and the kind (for example `43 bytes · UTF-8`), and SHALL add `looks like JSON` when the text parses as a JSON object or array.

#### Scenario: Text result
- **WHEN** the decoded bytes are the UTF-8 text `{"region": "eu-west-2", "retries": 3}`
- **THEN** the output shows the text and the status line reads its byte count, `UTF-8` and `looks like JSON`

#### Scenario: Image result
- **WHEN** the decoded bytes are a valid PNG image
- **THEN** the output shows the image scaled to fit the output area, with `PNG` and its width and height in pixels

#### Scenario: Binary result
- **WHEN** the decoded bytes are not text and not a supported image
- **THEN** the output says the data is binary, gives its size, and shows the first 256 bytes in hexadecimal

#### Scenario: Damaged image
- **WHEN** the decoded bytes start with an image signature but the image cannot be decoded
- **THEN** the output is treated as binary data and the app does not fail

### Requirement: File input
With File input selected, the input side SHALL accept a file from a file picker (a Choose file button) or by dropping a file onto the Base64 page. Dropping a file while Text input is selected SHALL switch to File input. The input side SHALL show the file name and size. In Encode, the file's bytes SHALL be encoded. In Decode, the file SHALL be read as Base64 text under the same rules as text input. Files larger than 50 MB SHALL be refused with a short explanation, and the previous input SHALL stay in place.

#### Scenario: Choose a file to encode
- **WHEN** the user selects Encode and File, then picks a 3-byte file containing `foo`
- **THEN** the input side shows the file name and `3 bytes`, and the output is `Zm9v`

#### Scenario: Drop a file
- **WHEN** the user drops a file onto the Base64 page while Text input is selected
- **THEN** File input becomes selected and the dropped file is loaded

#### Scenario: More than one file dropped
- **WHEN** the user drops several files at once
- **THEN** the first file is loaded and a note says only one file is used at a time

#### Scenario: File too large
- **WHEN** the user picks a 60 MB file
- **THEN** the tool says files up to 50 MB are supported and the previous input and output stay in place

#### Scenario: Unreadable file
- **WHEN** the chosen file cannot be read (for example it is locked by another program)
- **THEN** the tool shows a short explanation and the previous input stays in place

### Requirement: Input actions and status
The input side SHALL have Paste and Clear actions in Text input. Paste SHALL replace the input with the clipboard's text, reading the clipboard only when the user chooses Paste. Clear SHALL empty the input and the output. A status line under the input SHALL give its size and, in Decode, whether it is valid and in which alphabet (for example `60 characters · valid standard Base64`).

#### Scenario: Paste
- **WHEN** the clipboard holds `Zm9vYmFy` and the user chooses Paste in Decode
- **THEN** the input becomes `Zm9vYmFy` and the output shows `foobar`

#### Scenario: Paste with no text on the clipboard
- **WHEN** the clipboard holds no text and the user chooses Paste
- **THEN** a short note says there is no text to paste and the input is unchanged

#### Scenario: Clear
- **WHEN** the user chooses Clear
- **THEN** the input and the output are empty and the empty state is shown

### Requirement: Output actions
The output side SHALL offer Copy and Save as file. Copy SHALL put the output text on the clipboard and show a Copied confirmation for about two seconds; it SHALL be unavailable, with an explanation, when the output is an image or binary data. Save as file SHALL open a save dialog with a suggested file name and write the full output: Base64 text when encoding, the decoded bytes when decoding. Suggested names SHALL use the extension of the detected kind (`.png`, `.jpg`, `.gif`, `.webp`, `.txt`, `.json`, otherwise `.bin`), and SHALL start from the input file's name when there is one. Both actions SHALL be unavailable while the output is empty.

#### Scenario: Copy text output
- **WHEN** the output is `Zm9vYmFy` and the user chooses Copy
- **THEN** the clipboard holds `Zm9vYmFy` and the button shows Copied for about two seconds

#### Scenario: Save a decoded image
- **WHEN** the decoded output is a PNG and the user chooses Save as file
- **THEN** the save dialog suggests a name ending in `.png`, and the saved file is byte-for-byte the decoded data

#### Scenario: Save cancelled
- **WHEN** the user cancels the save dialog
- **THEN** nothing is written and the page is unchanged

#### Scenario: Copy unavailable for an image
- **WHEN** the decoded output is an image
- **THEN** Copy is unavailable and its tooltip says to use Save as file

### Requirement: Large output display
When the output text is longer than 1 MB, the output area SHALL show the beginning of the output with a note that it is truncated for display, and Copy and Save as file SHALL still use the full output.

#### Scenario: Truncated display
- **WHEN** a 5 MB file is encoded
- **THEN** the output area shows the start of the Base64 text with a truncation note, and Save as file writes the complete text

### Requirement: Empty state
When there is no input, the output side SHALL show a short hint for the current direction and input mode, and no error SHALL be shown.

#### Scenario: Empty encode
- **WHEN** the Base64 page opens with Encode and Text selected and no input
- **THEN** the output side shows a hint such as "Type or paste text to encode" and Copy and Save as file are unavailable

### Requirement: Keyboard and screen reader use
Every Base64 control SHALL be reachable with the keyboard in a logical order (choices, input, input actions, output actions), SHALL show a visible focus indicator, and SHALL have an accessible label. The choice groups SHALL behave as radio groups. The output and error regions SHALL be announced to screen readers when they change.

#### Scenario: Keyboard only
- **WHEN** a keyboard user opens Base64, tabs to the direction group, selects Decode with the arrow keys, tabs to the input and types valid Base64
- **THEN** the decoded output appears, and every control passed has a visible focus indicator and a label in the element tree
