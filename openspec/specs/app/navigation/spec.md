# app/navigation Specification

## Purpose

How people move around Swiss Tool: the sidebar, the pages it opens (Home, Favourites, Recent, Settings and each tool), favourite and recent tools, and how the window adapts to its size.

## Requirements

### Requirement: Sidebar layout
The sidebar SHALL show, from the top: the app name with a search button labelled "Search (Ctrl+K)"; links to Home, Favourites, Recent and Settings; a "Tools" heading; and the five tool groups in this order: Encode and decode, Security, QR codes, Data and conversion, Text, each listing its tools in catalog order. The link or tool for the current page SHALL be marked as current, visually and to screen readers.

#### Scenario: Current page marked
- **WHEN** Base64 is open
- **THEN** the Base64 row is highlighted and exposed as the current page, and no other row is

### Requirement: Tool groups open and close
Each tool group SHALL open and close when its heading is chosen, and SHALL expose whether it is expanded. On first run, only the group holding the current tool SHALL be open. Opening a tool from search or Home SHALL open its group if it is closed. Which groups are open SHALL be kept between runs.

#### Scenario: Toggle a group
- **WHEN** the Security group is closed and the user chooses its heading
- **THEN** the group opens, listing JWT, Certificate viewer, Key generator, Hash and Password generator

#### Scenario: Group opens for the current tool
- **WHEN** the Security group is closed and the user opens JWT from search
- **THEN** the Security group opens and JWT is marked as current

### Requirement: Starting page
The app SHALL open on the Home page.

#### Scenario: Start
- **WHEN** the app starts
- **THEN** the Home page is shown and Home is marked as current

### Requirement: Opening a tool
Choosing a tool in the sidebar, on Home, on the Favourites or Recent page, in search, or among Home's smart paste suggestions SHALL show that tool's page. A tool's input and choices SHALL stay in place when the user opens another page and comes back, for as long as the app is open. Every tool in the catalog SHALL open its working page; no tool SHALL show a page saying it arrives in a later build.

#### Scenario: Return to a tool
- **WHEN** the user types into Base64, opens Settings, and returns to Base64
- **THEN** the typed input and its output are still shown

#### Scenario: Every tool is built
- **WHEN** the user opens each of the 20 tools in the sidebar in turn
- **THEN** each one shows its own working page, and none shows a note that the tool arrives in a later build

### Requirement: Tool page header
Each tool page SHALL start with the tool's name as a heading, a one-line description, and a star button that adds the tool to favourites or removes it, labelled "Add to favourites" or "Remove from favourites" to match its state.

#### Scenario: Add a favourite
- **WHEN** Base64 is open and is not a favourite, and the user chooses the star
- **THEN** the star shows as filled, its label becomes "Remove from favourites", and Base64 appears on Home and the Favourites page

### Requirement: Favourites
Favourites SHALL be listed in the order they were added. The Favourites page SHALL list every favourite with its name, group and summary, and allow removing each one. When there are none, the page SHALL explain how to add one.

#### Scenario: Remove from the Favourites page
- **WHEN** the user removes JWT on the Favourites page
- **THEN** JWT disappears from the page, from Home and from search's Favourites tab, and its star is no longer filled

#### Scenario: No favourites
- **WHEN** there are no favourites and the user opens Favourites
- **THEN** the page explains that the star on any tool adds it here

### Requirement: Recent tools
Opening a tool page SHALL record it as the most recent tool, moving it to the top if it is already listed. The list SHALL keep the 10 most recent tools. The Recent page SHALL list them, most recent first, with their group and when each was last opened, written as relative time ("Just now", "2 minutes ago", "Yesterday", a weekday within the last week, otherwise a date). Home, Favourites, Recent and Settings SHALL NOT be recorded. When the list is empty, the page SHALL say that tools you open appear here.

#### Scenario: Reopening moves to the top
- **WHEN** the recent list is JWT, Base64 and the user opens Base64
- **THEN** the list is Base64, JWT

#### Scenario: Limit
- **WHEN** 11 different tools have been opened
- **THEN** the Recent page lists the 10 most recent

### Requirement: Home page
The Home page SHALL show a heading "Home", a one-line description saying that pasting suggests a tool and that nothing leaves this PC, the smart paste area, the favourites as cards with name and summary, and up to five recent tools with group and relative time. Each card and row SHALL open its tool. Each section SHALL show a short empty message when it has nothing to list. Home SHALL read the clipboard only when the user pastes, and SHALL NOT read it when it opens, when the window gains focus, or at any other time.

#### Scenario: Home with favourites and history
- **WHEN** Base64 and JWT are favourites and Certificate viewer was opened yesterday
- **THEN** Home shows Base64 and JWT cards, and a Recent row for Certificate viewer with "Security" and "Yesterday"

#### Scenario: First run
- **WHEN** the app starts for the first time
- **THEN** Home shows its heading and description, the empty smart paste area, and an empty message in both the Favourites and Recent sections

#### Scenario: Opening Home does not read the clipboard
- **WHEN** the clipboard holds a token and the user opens Home, or switches back to the app while Home is shown
- **THEN** the clipboard is not read and the smart paste area stays empty

### Requirement: Keyboard navigation
Every sidebar item SHALL be reachable with `Tab` and activated with `Enter` or `Space`, with a visible focus indicator. `Ctrl+K` SHALL open search and `Ctrl+,` SHALL open Settings from any page.

#### Scenario: Open a tool with the keyboard
- **WHEN** a keyboard user tabs to the Encode and decode heading, presses `Enter` to open it, tabs to Base64 and presses `Enter`
- **THEN** the Base64 page opens

### Requirement: Window size
The window SHALL open at 1040 by 720 pixels on first run and SHALL not be resizable below 640 by 480. When the window is narrower than 800 pixels, the sidebar SHALL hide and a menu button labelled "Show navigation" SHALL show it over the page; choosing a page SHALL hide it again. Tool pages that place panels side by side SHALL stack them vertically when there is not room for both. The user SHALL be able to resize the sidebar between 200 and 400 pixels when it is shown beside the page.

#### Scenario: Narrow window
- **WHEN** the user resizes the window to 700 pixels wide
- **THEN** the sidebar is hidden, a "Show navigation" button appears, and the Base64 input and output are stacked

#### Scenario: Wide again
- **WHEN** the window is widened back to 1040 pixels
- **THEN** the sidebar is shown beside the page at its previous width
