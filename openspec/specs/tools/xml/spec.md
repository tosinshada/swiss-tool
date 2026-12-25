# tools/xml Specification

## Purpose
The XML formatter formats, minifies and checks XML, points to the line and column of an error, and still formats broken XML as far as it can be read, without ever loading anything a document refers to.

## Requirements

### Requirement: Modes and options
The XML formatter page SHALL offer a choice of Format and Minify, and an Indent choice of 2 spaces, 4 spaces or Tab for Format. It SHALL open with Format and 2 spaces the first time it is opened in a run, and SHALL keep the choices and the input while the app stays open. The input and output SHALL be code editors with XML highlighting; the output SHALL be read-only, with Copy and Save as file buttons, and SHALL update as the user types or changes a choice. With empty input, the output SHALL show the hint "Paste or type XML to format it".

#### Scenario: Defaults
- **WHEN** the user opens XML formatter for the first time since the app started
- **THEN** Format and 2 spaces are selected and the output shows the hint

### Requirement: Format
Format SHALL put each element, comment and processing instruction on its own line, indented one level inside its parent. An element that holds only text SHALL stay on one line with its text. An element that mixes text with other elements, or has `xml:space="preserve"`, SHALL keep its contents exactly as written. The XML declaration, doctype, attributes, their quotes and order, entity references, CDATA sections and empty-element forms (`<a/>` or `<a></a>`) SHALL be kept as written.

#### Scenario: Nested elements
- **WHEN** the input is `<a><b x='1'>hi</b><c/></a>`
- **THEN** the output is the lines `<a>`, `  <b x='1'>hi</b>`, `  <c/>` and `</a>`

#### Scenario: Mixed text
- **WHEN** the input is `<p>one <b>two</b> three</p>`
- **THEN** the output is the same as the input

#### Scenario: CDATA
- **WHEN** an element holds `<![CDATA[a < b]]>`
- **THEN** the section is unchanged in the output

### Requirement: Minify
Minify SHALL remove whitespace between tags where an element holds no other text, and SHALL keep comments and everything Format keeps.

#### Scenario: Back to one line
- **WHEN** Minify is selected and the input is the formatted output of `<a><b x='1'>hi</b><c/></a>`
- **THEN** the output is `<a><b x='1'>hi</b><c/></a>`

### Requirement: Validation and errors
Input SHALL be checked against the well-formedness rules of XML 1.0 and for namespace prefixes that are never declared. The status line SHALL say "Well-formed XML" with the input's size when no problem is found. Otherwise an error beside the input SHALL give the line and column of the first problem and say what is wrong in plain words, and choosing it SHALL move the cursor there. At least these SHALL be reported: a closing tag that does not match, an element that is never closed, more than one root element, a repeated attribute, an attribute without quotes, a bare `&` or `<`, and an entity that is not defined. The page SHALL NOT claim that a document is valid against a schema.

#### Scenario: Mismatched tag
- **WHEN** the input is `<a>`, `<b></c>` and `</a>` on three lines
- **THEN** the error points to line 2, column 4 and says `</c>` does not match `<b>`, opened on line 2

#### Scenario: Bare ampersand
- **WHEN** the input is `<a>x & y</a>`
- **THEN** the error points to line 1, column 6 and says `&` must be written as `&amp;`

### Requirement: Broken XML is still formatted
When the input has a problem, the output SHALL still show it formatted as far as it can be read, with a note above it saying that the XML has an error and the result is a best effort. Nothing SHALL be added, removed or changed apart from whitespace between tags. A closing tag SHALL close the nearest open element of the same name, or stand on its own line when there is none. Where the text can no longer be read as XML, such as a tag that is never finished, the rest SHALL be shown as written.

#### Scenario: Several root elements
- **WHEN** the input is `<a><b/></a><c/>`
- **THEN** the error says a document has one root element, and the output shows both elements formatted

#### Scenario: Undeclared prefix
- **WHEN** the input is `<ac:body><p>x</p></ac:body>`
- **THEN** the error says the prefix `ac` is not declared, and the output is fully formatted

#### Scenario: Missing closing tag
- **WHEN** the input is `<foo><bar>abc</bar><bar>abc</foo>`
- **THEN** the error says `<bar>` is never closed, and the output holds every tag of the input and no others

### Requirement: Nothing is loaded or expanded
The tool SHALL NOT open any file or address that a document refers to, and SHALL NOT expand entities. A document that declares its own entities SHALL keep both the declarations and the references as written.

#### Scenario: External entity
- **WHEN** the doctype declares `<!ENTITY x SYSTEM "file:///c:/windows/win.ini">` and the document uses `&x;`
- **THEN** the output holds `&x;` as written and no file is read

#### Scenario: Entity bomb
- **WHEN** the doctype declares entities nested ten levels deep that would expand to gigabytes
- **THEN** the document is formatted at once with its references as written

### Requirement: Large input
Input over 1 MB SHALL be formatted in the background with a working state, keeping the window responsive, and only the result for the newest input SHALL be shown.

#### Scenario: Large document
- **WHEN** the user pastes 20 MB of XML
- **THEN** the output shows "Working…" until the result appears, and the window stays responsive
