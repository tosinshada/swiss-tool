# Spec Delta

## REMOVED Requirements

### Requirement: Opening tools
**Reason**: Every tool in the catalog is now built, so the page for a tool not yet built is gone, and smart paste adds a new way to open a tool.
**Migration**: Replaced by "Opening a tool" below, which keeps the rest of this requirement and its "Return to a tool" scenario.

## ADDED Requirements

### Requirement: Opening a tool
Choosing a tool in the sidebar, on Home, on the Favourites or Recent page, in search, or among Home's smart paste suggestions SHALL show that tool's page. A tool's input and choices SHALL stay in place when the user opens another page and comes back, for as long as the app is open. Every tool in the catalog SHALL open its working page; no tool SHALL show a page saying it arrives in a later build.

#### Scenario: Return to a tool
- **WHEN** the user types into Base64, opens Settings, and returns to Base64
- **THEN** the typed input and its output are still shown

#### Scenario: Every tool is built
- **WHEN** the user opens each of the 16 tools in the sidebar in turn
- **THEN** each one shows its own working page, and none shows a note that the tool arrives in a later build

## MODIFIED Requirements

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
