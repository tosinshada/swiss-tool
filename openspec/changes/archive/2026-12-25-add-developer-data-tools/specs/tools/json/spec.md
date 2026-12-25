# Spec Delta

## ADDED Requirements

### Requirement: Tree view
In Tree, the output SHALL show the document as a tree. Each row SHALL show its key or array index and its value as written, coloured by type; an object or array SHALL show how many members or items it holds (for example `{3 keys}` or `[12 items]`), and long strings SHALL be shortened to one line. The document's first level SHALL be open at first. Each branch SHALL open and close with the mouse and the keyboard, and Expand all and Collapse all buttons SHALL act on the whole tree. When expanding all would show more than 100,000 rows, whole levels SHALL be opened from the top while they fit in that limit, with a note saying so. Sort keys SHALL also order the tree. Invalid JSON SHALL give the same errors as in Format.

#### Scenario: First view
- **WHEN** Tree is selected and the input is `{"user": {"id": 7, "tags": ["a", "b"]}, "ok": true}`
- **THEN** the tree shows `user` closed, marked `{2 keys}`, and `ok` with `true`

#### Scenario: Expand and collapse all
- **WHEN** the user chooses Expand all and then Collapse all
- **THEN** every key and item is shown, and then only the first level

#### Scenario: Keyboard
- **WHEN** focus is on the closed `user` row and the user presses `Right`
- **THEN** `user` opens, and pressing `Left` closes it again

#### Scenario: Very large document
- **WHEN** the user chooses Expand all on a document with 2,000,000 values
- **THEN** the tree opens as many whole levels as fit in 100,000 rows, a note says so, and the window stays responsive

### Requirement: Search in the tree
Tree SHALL have a search field that finds text in keys and in values, ignoring letter case, across the whole document including closed branches. It SHALL show the number of matches and which one is current ("3 of 12"), with Next and Previous buttons; `Enter` SHALL go to the next match and `Shift+Enter` to the previous one. Going to a match SHALL open the branches that hold it, select its row and scroll to it. Matches on screen SHALL be marked.

#### Scenario: Match in a closed branch
- **WHEN** `user` is closed and the user searches for `TAGS` and presses `Enter`
- **THEN** `user` opens, the `tags` row is selected, and the count reads "1 of 1"

#### Scenario: Nothing found
- **WHEN** the user searches for `zzz`
- **THEN** the search says "No matches" and the tree does not change

### Requirement: Copy path and value
The selected row's path SHALL be shown under the tree, with Copy path and Copy value buttons, which SHALL also be in the row's context menu. The path SHALL be a JSONPath: `$` for the document, `.name` for keys made only of letters, digits and underscores that do not start with a digit, `['name']` for other keys, with quotes and backslashes escaped, and `[n]` for array items, counted from 0. Copy value SHALL copy a string's decoded text, any other plain value as written, and an object or array as formatted JSON.

#### Scenario: Path to an item
- **WHEN** the user selects the second item of `tags` in `{"user": {"tags": ["a", "b"]}}` and chooses Copy path
- **THEN** the clipboard holds `$.user.tags[1]`

#### Scenario: Key that needs quotes
- **WHEN** the selected row is the key `content-type` at the top of the document
- **THEN** its path is `$['content-type']`

#### Scenario: Copy a branch
- **WHEN** `tags` is selected and the user chooses Copy value
- **THEN** the clipboard holds the array as JSON indented by the chosen indent

## MODIFIED Requirements

### Requirement: Modes and options
The JSON formatter page SHALL offer a choice of Format, Minify and Tree, an Indent choice of 2 spaces, 4 spaces or Tab (for Format), and a Sort keys switch. It SHALL open with Format, 2 spaces and Sort keys off the first time it is opened in a run, and SHALL keep the choices and the input while the app stays open. The input and output SHALL be code editors with JSON highlighting; in Format and Minify the output SHALL be read-only text, with Copy and Save as file buttons, and in Tree it SHALL be the tree view. The output SHALL update as the user types or changes a choice. With empty input, the output SHALL show the hint "Paste or type JSON to format it".

#### Scenario: Defaults
- **WHEN** the user opens JSON formatter for the first time since the app started
- **THEN** Format, 2 spaces and Sort keys off are selected and the output shows the hint

### Requirement: Large input
Input over 1 MB SHALL be formatted, or read into a tree, in the background with a working state, keeping the window responsive, and only the result for the newest input SHALL be shown.

#### Scenario: Large file pasted
- **WHEN** the user pastes 20 MB of JSON
- **THEN** the output shows "Working…" until the formatted result appears, and the window stays responsive
