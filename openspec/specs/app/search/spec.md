# app/search Specification

## Purpose

The search box over the app, opened with Ctrl+K or the sidebar search button, for finding and opening any tool or quick action from the keyboard.

## Requirements

### Requirement: Opening and closing search
The search box SHALL open over the current page when the user presses `Ctrl+K` anywhere in the app, including while typing in a tool's input, or chooses the search button in the sidebar. It SHALL open with an empty query, the All tab selected, and keyboard focus in the query field. It SHALL close when the user presses `Esc`, clicks outside it, or opens a result, and focus SHALL then return to where it was before search opened, unless a result moved the user to another page. Pressing `Ctrl+K` while search is open SHALL close it.

#### Scenario: Open with the keyboard while typing
- **WHEN** the cursor is in the Base64 input and the user presses `Ctrl+K`
- **THEN** the search box opens with focus in the query field, and no `k` is typed into the Base64 input

#### Scenario: Close with Esc
- **WHEN** search is open and the user presses `Esc`
- **THEN** search closes and focus returns to the Base64 input

#### Scenario: Close by clicking outside
- **WHEN** search is open and the user clicks the dimmed page behind it
- **THEN** search closes and nothing behind it is activated

### Requirement: Results with an empty query
With an empty query on the All tab, search SHALL list the quick actions and then the recent tools, most recent first. With no recent tools, it SHALL list all tools in sidebar order instead.

#### Scenario: Empty query with history
- **WHEN** the user opens search after opening JWT and then Base64
- **THEN** the list shows the quick actions, then a "Recent tools" heading with Base64 then JWT

#### Scenario: Empty query on first run
- **WHEN** the user opens search before opening any tool
- **THEN** the list shows the quick actions, then every tool in sidebar order

### Requirement: Matching
As the user types, search SHALL filter tools and quick actions, ignoring case and leading or trailing spaces. A tool SHALL match on its name, group, summary or registered search terms. Results SHALL be ordered: name starts with the query, then a word in the name starts with the query, then a search term matches, then the group or summary contains the query; ties keep sidebar order. Each tool result SHALL show the tool name and its group.

#### Scenario: Match by name
- **WHEN** the user types `base`
- **THEN** Base64 is the first result, shown with "Encode and decode"

#### Scenario: Match by search term
- **WHEN** the user types `b64`
- **THEN** Base64 is listed

#### Scenario: No matches
- **WHEN** the user types `zzz`
- **THEN** the list says no tools or actions match `zzz`

### Requirement: Filter tabs
Search SHALL have five tabs: All, Tools, Actions, Recent and Favourites. Tools SHALL list only tools, Actions only quick actions, Recent only recent tools, and Favourites only favourite tools, each filtered by the query. The tabs SHALL be selectable with the mouse and with `Ctrl+Tab` and `Ctrl+Shift+Tab`.

#### Scenario: Favourites tab
- **WHEN** Base64 and JWT are favourites and the user selects the Favourites tab
- **THEN** only Base64 and JWT are listed

#### Scenario: Switch tabs from the keyboard
- **WHEN** the All tab is selected and the user presses `Ctrl+Tab`
- **THEN** the Tools tab is selected

### Requirement: Keyboard selection
The first result SHALL be highlighted whenever the results change. The `Up` and `Down` arrow keys SHALL move the highlight, stopping at the first and last result, and keep it in view. `Enter` SHALL open the highlighted result. Results SHALL also open with a single click.

#### Scenario: Open the second result
- **WHEN** the results are Base64 then URL and the user presses `Down` then `Enter`
- **THEN** URL opens and search closes

### Requirement: Quick actions
Search SHALL offer these quick actions, each with its shortcut shown where one exists: "Go to Home", "Open Settings" (`Ctrl+,`), and, when a tool is open, "Add to favourites" or "Remove from favourites" for that tool. Actions SHALL be matched by their label.

#### Scenario: Toggle favourite from search
- **WHEN** Base64 is open and not a favourite, and the user opens search, types `fav` and presses `Enter`
- **THEN** Base64 becomes a favourite and search closes

#### Scenario: Settings shortcut
- **WHEN** the user presses `Ctrl+,` anywhere in the app
- **THEN** the Settings page opens

### Requirement: Search is accessible
The search box SHALL be a modal dialog labelled "Search", its query field SHALL be labelled, the tabs SHALL behave as a tab list, and the highlighted result SHALL be exposed to screen readers as the active option. While search is open, keyboard focus SHALL stay inside it.

#### Scenario: Focus stays inside
- **WHEN** search is open and the user presses `Tab` repeatedly
- **THEN** focus moves between the query field, the results and the tabs, and never reaches the page behind
