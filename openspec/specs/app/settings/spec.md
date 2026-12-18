# app/settings Specification

## Purpose

The Settings page and the app's appearance: choosing a light or dark theme or following Windows, and the rules for what the app saves between runs and what it never saves.

## Requirements

### Requirement: Theme follows Windows by default
The app SHALL use light or dark colours to match the Windows app mode when the theme setting is "Use system setting", which is the default. While the app is running, a change to the Windows mode SHALL be applied without a restart.

#### Scenario: First run in dark mode
- **WHEN** the app starts for the first time and Windows is set to dark mode
- **THEN** the app uses the dark theme

#### Scenario: Windows mode changes while open
- **WHEN** the theme setting is "Use system setting" and the user switches Windows from light to dark
- **THEN** the app switches to the dark theme without a restart

### Requirement: Manual theme override
The Settings page SHALL offer a Theme choice of "Use system setting", "Light" and "Dark". A change SHALL apply to the whole app immediately and SHALL be kept between runs. With Light or Dark chosen, the app SHALL ignore the Windows mode.

#### Scenario: Choose dark
- **WHEN** Windows is in light mode and the user chooses Dark
- **THEN** the whole app, including the sidebar and any open search box, switches to the dark theme at once

#### Scenario: Override survives restart
- **WHEN** the user chooses Light, closes the app and opens it again while Windows is in dark mode
- **THEN** the app opens in the light theme

### Requirement: Settings page content
The Settings page SHALL show, in two groups: under "Appearance and behaviour", the Theme choice and the search shortcut (`Ctrl+K`, shown but not changeable in this version); under "Privacy and security", a statement that the app works offline and a "Recent tools" row with a Clear history action. The page SHALL end with the app's name and version.

#### Scenario: Page layout
- **WHEN** the user opens Settings
- **THEN** the page shows the Theme choice, the search shortcut, the offline statement, the Clear history action and `Swiss Tool 0.1.0`

### Requirement: Clear recent history
Choosing Clear history SHALL remove every entry from the recent tools list, on the Home and Recent pages and in search, and SHALL confirm with a short message. Favourites SHALL NOT be affected. When the list is already empty, the action SHALL be unavailable.

#### Scenario: Clear history
- **WHEN** three tools are in the recent list and the user chooses Clear history
- **THEN** the recent list is empty everywhere, a short "History cleared" message appears, and favourites are unchanged

### Requirement: What the app saves
The app SHALL save, per Windows user, only: the theme setting, the favourite tools, the recent tools (tool identifier and time opened), which sidebar groups are open, the sidebar width, and the window size, position and maximised state. Changes SHALL be saved without the user taking any action and SHALL survive a restart.

#### Scenario: Favourites survive restart
- **WHEN** the user adds Base64 to favourites, closes the app and opens it again
- **THEN** Base64 is still a favourite

#### Scenario: Window placement restored
- **WHEN** the user moves and resizes the window, closes the app and opens it again
- **THEN** the window opens at the same size and position

#### Scenario: Window would be off screen
- **WHEN** the saved position is no longer on any connected display
- **THEN** the window opens at its saved size, centred on the primary display

### Requirement: What the app never saves
The app SHALL NOT write tool inputs, tool outputs, clipboard contents, file contents or file paths to disk, except when the user saves an output with Save as file. Tool inputs SHALL be kept in memory only while the app is open.

#### Scenario: Inputs gone after restart
- **WHEN** the user types text into Base64, closes the app and opens it again
- **THEN** the Base64 input is empty, and the saved settings file contains no part of that text

### Requirement: Damaged settings file
When the saved settings cannot be read, the app SHALL start with default settings, SHALL keep the unreadable file aside rather than delete it, and SHALL NOT fail to start.

#### Scenario: Corrupt settings
- **WHEN** the settings file contains invalid data
- **THEN** the app starts with the system theme and no favourites or recent tools, and the damaged file is kept under another name

### Requirement: No network access
The app SHALL make no network requests.

#### Scenario: Offline use
- **WHEN** the PC has no network connection
- **THEN** every feature in this change works the same as when it is connected
