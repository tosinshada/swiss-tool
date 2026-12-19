# app/accessibility Specification

## Purpose

App-wide accessibility rules for Swiss Tool: what screen readers are told about every control, how the keyboard moves through each page, how much contrast colours have, and how the app behaves at larger display scales. They apply to every page on top of each page's own spec.

## Requirements

### Requirement: Every control has a name and role
Every interactive element on every page, dialog and overlay SHALL expose a role and a non-empty accessible name to screen readers. Buttons that show only an icon SHALL have a name that says what they do, such as "Copy", "Add to favourites" or "Show navigation". Text boxes SHALL be named by their visible heading or label. Where one page shows several controls with the same visible text, such as a Copy button on each result, each SHALL have a name that says which item it acts on, such as "Copy SHA-256".

#### Scenario: Icon-only button
- **WHEN** a screen reader reaches the star beside a tool's title
- **THEN** it hears a button named "Add to favourites" or "Remove from favourites"

#### Scenario: Repeated Copy buttons
- **WHEN** the Hash page shows results for several algorithms and a screen reader moves through their Copy buttons
- **THEN** each button's name includes its algorithm, such as "Copy SHA-256"

#### Scenario: No unnamed controls anywhere
- **WHEN** each design scene is rendered in light and dark and its accessibility tree is read
- **THEN** no interactive element in any of them lacks a role or a name

### Requirement: Images are described
Every image that carries information SHALL have a text description. A QR code preview SHALL be described as "QR code for" followed by its content (shortened if long). A decoded image preview in Base64 SHALL be described by its format and pixel size. An image opened in QR code's Read mode SHALL be described by its file name, or as a pasted image. Decorative icons beside text that already says the same thing SHALL be hidden from screen readers.

#### Scenario: QR preview
- **WHEN** QR code makes a code for `https://example.com` and a screen reader reaches the preview
- **THEN** it hears "QR code for https://example.com"

#### Scenario: Decorative icon
- **WHEN** a screen reader reaches the "Signature verified" status on the JWT page
- **THEN** it hears the status text once, and the shield icon beside it is not announced separately

### Requirement: Control states are exposed
Controls SHALL expose their state to screen readers as well as showing it: sidebar groups whether they are expanded, the current page's sidebar row that it is current, segmented choices and tabs which option is selected, switches whether they are on, and disabled buttons that they are unavailable. A secret shown as "Hidden" SHALL expose no part of the secret's text to screen readers until it is revealed.

#### Scenario: Segmented choice
- **WHEN** Base64 is set to Decode and a screen reader reaches the Encode and Decode choice
- **THEN** it hears a radio group in which Decode is selected

#### Scenario: Hidden private key
- **WHEN** the key generator has made a key that is still hidden and the accessibility tree is read
- **THEN** the tree holds the "Hidden" status and no part of the private key

### Requirement: Keyboard order follows reading order
On every page, `Tab` SHALL move focus through every interactive element in reading order, top to bottom and then left to right within a row, and `Shift+Tab` SHALL move back in the reverse order. No element SHALL be skipped or reachable only with a mouse. Focus SHALL NOT be trapped, except inside search and the modal dialogs, where it SHALL cycle within them until they close. When a dialog or search closes, focus SHALL return to the element that opened it, unless it opened a page. When a page opens, however it was opened, focus SHALL move to the first control at the top of the page, and the page's main region SHALL carry the page's name. In a text box, `Tab` SHALL move focus on rather than type a tab.

#### Scenario: Tab through a tool page
- **WHEN** a keyboard user opens the JWT page from the sidebar with a token decoded and presses `Tab` repeatedly
- **THEN** focus starts on Paste, the first control in the page header, and visits every interactive element on the page once, in the order the elements appear from top to bottom and left to right, with none skipped

#### Scenario: Tab out of a text box
- **WHEN** focus is in the Hash page's input and the user presses `Tab`
- **THEN** focus moves to the next control and no tab is typed

#### Scenario: Dialog returns focus
- **WHEN** the certificate viewer's password dialog is open and the user presses `Escape`
- **THEN** the dialog closes and focus returns to Open file

### Requirement: Focus is always visible
The element with keyboard focus SHALL always show a focus indicator at least 2 pixels thick, with a contrast of at least 3:1 against the colours next to it, in both themes. The focus indicator SHALL NOT be hidden behind another element or clipped by a scrolling area. When focus moves to an element outside the visible part of a scrolling page, the page SHALL scroll to show it.

#### Scenario: Focus scrolls into view
- **WHEN** the certificate viewer shows a long chain and the user tabs to a Copy button below the visible area
- **THEN** the page scrolls so the focused button and its focus ring are fully visible

### Requirement: Colour contrast
In both the light and dark themes, text SHALL have a contrast ratio of at least 4.5:1 against every surface it is drawn on, or 3:1 for text of 18.5 pixels and larger or bold text of 14 pixels and larger (WCAG 2.2 AA). The edges of text boxes, buttons, switches and segmented controls, and the icons that carry meaning (such as error, warning and success icons), SHALL have a contrast ratio of at least 3:1 against the surface around them. Placeholder and hint text SHALL meet the same 4.5:1 rule as other text. Disabled controls are exempt.

#### Scenario: Muted text on a card
- **WHEN** a description in the muted colour is drawn on a card in light or dark
- **THEN** its contrast ratio against the card is at least 4.5:1

#### Scenario: Text box edge
- **WHEN** an empty text box is drawn on the page surface in the light theme
- **THEN** its edge, or the line along its bottom edge, has a contrast ratio of at least 3:1 against the page surface

#### Scenario: Error text
- **WHEN** an error message is drawn in its error box in light or dark
- **THEN** both the text and the error icon have a contrast ratio of at least 4.5:1 and 3:1 against the box

### Requirement: Colour is not the only signal
Information shown with colour SHALL also be shown in text or by shape. Errors, warnings and successes SHALL have an icon and words. Text compare SHALL state the number of changed, added and removed lines in words, and screen readers SHALL hear whether each line was added, removed or changed. Regex matches SHALL be listed in the Matches card as well as highlighted.

#### Scenario: Diff without colour
- **WHEN** a screen reader moves through Text compare's Differences card
- **THEN** each changed line is announced as added, removed or changed, as well as its text

### Requirement: Changes are announced
Changes that happen without moving focus SHALL be announced to screen readers politely, without interrupting what is being read: a copy ("Copied"), a finished background task (such as a generated key or a hashed file, never with key material), a note under an input, smart paste's suggestion count, a match against an expected hash, and a cleared history. Errors that stop a task, such as a wrong `.pfx` password, SHALL be announced at once.

#### Scenario: Key finished
- **WHEN** an RSA 4096 key finishes generating while focus stays on Generate
- **THEN** a screen reader hears that the key is ready, and hears no part of the key

#### Scenario: Wrong password
- **WHEN** the user enters a wrong password for a `.pfx` file
- **THEN** a screen reader hears "That password didn't open the file." at once

### Requirement: Display scaling
The app SHALL stay fully usable at Windows display scales of 100%, 125%, 150%, 175% and 200%: no text SHALL be clipped or overlap other text, and every control SHALL stay reachable by scrolling, at the default window size and at the smallest window size.

#### Scenario: 200% scale
- **WHEN** the display scale is 200% and the user opens each tool page at the default window size
- **THEN** no text is clipped or overlapping, and every control can be reached by scrolling or with the keyboard

### Requirement: Known gaps are recorded
Any Windows accessibility setting the app does not follow in this version, such as contrast themes, the Windows text size setting or turning off animation effects, SHALL be listed with its effect in the app's UI rules. These gaps SHALL NOT include anything that stops a keyboard or screen reader user from completing a tool's main task.

#### Scenario: Contrast theme
- **WHEN** the user turns on a Windows contrast theme and the app does not follow it
- **THEN** that gap is listed in the UI rules, and the app keeps its own light or dark colours with the contrast this spec requires
