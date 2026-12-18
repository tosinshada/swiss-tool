# tools/compare Specification

## Purpose

The Text compare tool shows what changed between two texts, line by line and word by word, side by side or inline, with options to ignore whitespace and case.

## Requirements

### Requirement: Two texts
The page SHALL have two editable panes, Original and Changed, each with Paste and Open… buttons and a label naming the source ("pasted", or the file name). Each pane SHALL accept a dropped file. Files SHALL be read as UTF-8 text; a file that is not valid UTF-8 text or is larger than 10 MB SHALL give an error naming the file, and the pane SHALL keep its earlier text. A Swap sides button SHALL exchange the two texts and their labels. The texts, labels and options SHALL be kept while the app stays open.

#### Scenario: Open a file
- **WHEN** the user chooses Open… on Original and picks `appsettings.json`
- **THEN** the Original pane shows the file's text and its label reads "Original · appsettings.json"

#### Scenario: Swap
- **WHEN** the user chooses Swap sides
- **THEN** the Original and Changed texts and labels exchange places and the differences are shown the other way round

#### Scenario: Binary file
- **WHEN** the user drops a PNG on the Changed pane
- **THEN** an error says the file is not text, and the Changed pane keeps its earlier text

### Requirement: Differences
The page SHALL compare the two texts line by line and update as the user types. Removed and added lines SHALL each be marked with a bar at the left edge and a tinted background in its own colour, and screen readers SHALL hear them as removed or added lines. Within a changed line the words that differ SHALL be highlighted. Line numbers SHALL be shown for both texts. A summary SHALL count changed, added and removed lines ("4 changed · 1 added"). When the texts are identical, the summary SHALL say "No differences".

#### Scenario: One changed line
- **WHEN** Original has the line `"Default": "Information",` and Changed has `"Default": "Debug",` at the same place
- **THEN** the line is shown as changed, with `Information` and `Debug` highlighted, and the summary counts 1 changed

#### Scenario: Identical
- **WHEN** both texts are the same
- **THEN** the summary says "No differences"

### Requirement: Layout choice
The page SHALL offer a Side by side or Inline choice, Side by side by default. Side by side SHALL show the two texts in aligned columns. Inline SHALL show one column with removed lines followed by added lines. Below 720 points of content width, the page SHALL use Inline whatever the choice.

#### Scenario: Inline
- **WHEN** the user selects Inline
- **THEN** one column is shown, with each removed line followed by the added line that replaced it

### Requirement: Ignore options
The page SHALL offer Ignore whitespace and Ignore case switches, both off by default. With Ignore whitespace on, lines that differ only in spaces or tabs SHALL count as the same. With Ignore case on, lines that differ only in letter case SHALL count as the same. Lines treated as the same SHALL be shown as unchanged, with the Changed text's version shown.

#### Scenario: Whitespace
- **WHEN** Original has `a = 1` and Changed has `a  =  1  `, and Ignore whitespace is on
- **THEN** the line is shown as unchanged and the summary says "No differences"

#### Scenario: Case
- **WHEN** Original has `Region` and Changed has `region`, and Ignore case is on
- **THEN** the line is shown as unchanged

### Requirement: Large texts stay responsive
Comparing texts with more than 10,000 lines in total SHALL run in the background with a working state, keeping the window responsive, and only the result for the newest texts SHALL be shown.

#### Scenario: Large files
- **WHEN** both panes hold 50,000-line files
- **THEN** the page shows a working state, then the differences, and scrolling stays smooth
