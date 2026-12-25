# Spec Delta

## MODIFIED Requirements

### Requirement: Opening a tool
Choosing a tool in the sidebar, on Home, on the Favourites or Recent page, in search, or among Home's smart paste suggestions SHALL show that tool's page. A tool's input and choices SHALL stay in place when the user opens another page and comes back, for as long as the app is open. Every tool in the catalog SHALL open its working page; no tool SHALL show a page saying it arrives in a later build.

#### Scenario: Return to a tool
- **WHEN** the user types into Base64, opens Settings, and returns to Base64
- **THEN** the typed input and its output are still shown

#### Scenario: Every tool is built
- **WHEN** the user opens each of the 20 tools in the sidebar in turn
- **THEN** each one shows its own working page, and none shows a note that the tool arrives in a later build
