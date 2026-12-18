# tools/qr Specification

## Purpose

The QR code tool makes QR codes from text or URLs, with error correction, size and margin options, exported as an image, PNG or SVG, and reads QR codes from image files, dropped images and pasted screenshots, all offline.

## Requirements

### Requirement: Two modes
The QR code page SHALL offer a Make and Read choice. It SHALL open in Make the first time it is opened in a run, and SHALL keep the chosen mode and each mode's content while the app stays open.

#### Scenario: Default mode
- **WHEN** the user opens QR code for the first time since the app started
- **THEN** Make is selected and the content field is empty

#### Scenario: Modes keep their content
- **WHEN** the user types content in Make, switches to Read and opens an image, then switches back to Make
- **THEN** the typed content and its preview are still there, and switching to Read again shows the same image and result

### Requirement: Make a code
In Make, the page SHALL have a Content field, and the preview SHALL update as the user types or changes an option, without a separate Generate action. The content SHALL be encoded as UTF-8, and the tool SHALL choose the smallest QR version that holds it. The status line under the field SHALL give the number of characters. The code SHALL always be drawn dark on light, whatever the app theme.

#### Scenario: URL
- **WHEN** the content is `https://status.example.com/incidents/2026-12-18`
- **THEN** the status line reads `47 characters` and the preview shows a QR code that reads back as exactly that text

#### Scenario: Non-ASCII text
- **WHEN** the content is `Café ☕`
- **THEN** the generated code reads back as `Café ☕`

#### Scenario: Dark theme
- **WHEN** the app uses the dark theme
- **THEN** the preview is still dark modules on a light background

### Requirement: Code options
Make SHALL offer three labelled choices:
- **Error correction:** Low, Medium, Quartile or High, with a line explaining the selected level (for example "Medium survives about 15% damage. Use High for printed codes."). Low survives about 7%, Quartile about 25% and High about 30%.
- **Size:** 256, 512 or 1024 pixels.
- **Margin:** 4 modules, 2 modules or None.
The page SHALL open with Medium, 512 pixels and 4 modules selected the first time it is opened in a run.

#### Scenario: Defaults
- **WHEN** the user opens Make for the first time since the app started
- **THEN** Medium, 512 px and 4 modules are selected

#### Scenario: Higher correction makes a denser code
- **WHEN** the content stays the same and the user changes Low to High
- **THEN** the preview updates to a code with the same or more modules that reads back as the same text

#### Scenario: Margin
- **WHEN** the user selects None
- **THEN** the code's dark modules reach the edge of the image

### Requirement: Content too long
When the content does not fit in a QR code at the selected error correction, the tool SHALL keep the content unchanged, show no preview, and explain the limit, saying how many characters fit at this level and, when a lower level would fit, suggesting the highest lower level that fits. Empty content SHALL show the empty state, not an error.

#### Scenario: Too long for High
- **WHEN** the content is 2,000 ASCII characters and High is selected
- **THEN** the error says the content is too long for High error correction, gives the limit, and suggests Medium, the highest level that fits

#### Scenario: Too long at any level
- **WHEN** the content is 5,000 characters
- **THEN** the error says the content is too long for a QR code and gives the largest limit

### Requirement: Exports
Make SHALL offer Copy image, Save PNG and Save SVG, unavailable while there is no preview. Copy image SHALL put the code on the clipboard as an image at the selected size and confirm with Copied. Save PNG SHALL write a square PNG of exactly the selected size, with every module the same whole number of pixels and any leftover pixels added equally to the light border. Save SVG SHALL write a vector image of the same code whose width and height are the selected size. Suggested file names SHALL be `qr-code.png` and `qr-code.svg`. Cancelling a save SHALL write nothing.

#### Scenario: Save PNG
- **WHEN** the size is 512 px and the user saves a PNG
- **THEN** the file is a 512 × 512 PNG that reads back as the content

#### Scenario: Save SVG
- **WHEN** the user saves an SVG
- **THEN** the file is an SVG with width and height of the selected size that, rendered, reads back as the content

#### Scenario: Copy image
- **WHEN** the user chooses Copy image
- **THEN** the clipboard holds an image of the code and the button shows Copied for about two seconds

### Requirement: Read a code
In Read, the page SHALL accept an image from an Open image button (file picker), a dropped file, or a pasted image (a Paste image button, or `Ctrl+V` while the page is focused outside a text field). It SHALL accept PNG, JPEG, GIF (first frame) and WebP images up to 50 MB and 64 megapixels. Dropping an image while Make is selected SHALL switch to Read. The page SHALL show the image and, for each QR code found, the decoded text with a Copy action. Decoded text SHALL be shown as plain text; the tool SHALL NOT open links. Decoding SHALL run in the background with a working state for large images.

#### Scenario: Screenshot from the clipboard
- **WHEN** the clipboard holds a screenshot containing one QR code and the user presses `Ctrl+V` in Read
- **THEN** the screenshot is shown and the code's text is listed with a Copy action

#### Scenario: Read back a generated code
- **WHEN** the user saves a PNG in Make and opens that file in Read
- **THEN** the decoded text equals the content that was encoded

#### Scenario: Several codes
- **WHEN** the image contains two QR codes
- **THEN** both decoded texts are listed

#### Scenario: Link not opened
- **WHEN** the decoded text is a URL
- **THEN** it is shown as text with Copy, and nothing is opened

#### Scenario: Drop in Make
- **WHEN** the user drops an image while Make is selected
- **THEN** Read becomes selected and the image is read

### Requirement: Read errors
When no QR code is found, the tool SHALL say so and suggest cropping closer or using a sharper image, and SHALL keep the image shown. When the file is not a supported image, is too large, or cannot be read, the tool SHALL explain why and keep the previous image and result. When Paste image finds no image on the clipboard, a note SHALL say so and nothing else SHALL change.

#### Scenario: No code in the image
- **WHEN** the user opens a photo with no QR code
- **THEN** the page shows the photo and says no QR code was found, with the suggestion

#### Scenario: Not an image
- **WHEN** the user drops a PDF
- **THEN** the page says only PNG, JPEG, GIF and WebP images can be read, and the previous result stays

#### Scenario: Clipboard without an image
- **WHEN** the clipboard holds only text and the user chooses Paste image
- **THEN** a note says there is no image on the clipboard

### Requirement: Empty states and keyboard use
With no content in Make, the preview SHALL show a hint such as "Type text or a URL to make a code" and the exports SHALL be unavailable. With no image in Read, the page SHALL show a drop area naming the accepted formats beside Open image and Paste image. Every control SHALL be reachable with the keyboard, SHALL show a visible focus indicator and SHALL have an accessible label; the preview SHALL have a text alternative that includes the encoded content, and new results and errors SHALL be announced to screen readers.

#### Scenario: Preview label
- **WHEN** the content is `https://example.com`
- **THEN** the preview's label in the element tree says it is a QR code for `https://example.com`

#### Scenario: Keyboard only
- **WHEN** a keyboard user types content, selects High with the arrow keys and tabs to Save PNG
- **THEN** each control passed had a visible focus indicator and a label in the element tree
