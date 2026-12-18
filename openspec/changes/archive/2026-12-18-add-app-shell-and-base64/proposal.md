# Proposal

## Why

The foundation and the approved Workbench design are in place, but the app is still a placeholder: a flat sidebar and a "not built yet" page. Step 3 of the build order makes one tool work end to end, with the real shell around it, so the remaining 15 tools can copy a proven pattern. It is also the first time we find out whether Rune can match the approved design and whether the untested Windows features (clipboard, file picker, drag and drop) work in the real app.

## What Changes

- Replace the placeholder shell with the approved Workbench shell: a sidebar with Home, Favourites, Recent and Settings, then the five tool groups as folders that open and close, with the current page highlighted.
- Add a Home page that lists favourite tools and recently opened tools. The "You pasted" smart-paste area is not part of this change (build step 5).
- Add Favourites and Recent pages, and a way to add or remove the open tool from favourites (a star button in the tool header; the approved design does not draw one, so this is a small design addition).
- Add the search box over the app, opened by the sidebar search button or `Ctrl+K`, with tabs (All, Tools, Actions, Recent, Favourites), keyboard navigation, and a few quick actions (Home, Settings, toggle favourite). The design's "Paste and find the right tool" and "Open a file" actions wait for smart paste.
- Add a Settings page with Theme (follow Windows, Light, Dark), the search shortcut shown read-only, the offline statement, Clear recent history, and the app version. The design's Smart paste and Clear copied secrets rows arrive with the features they control.
- Add light and dark themes from the approved colour tokens, following Windows by default, with the manual override from Settings applied immediately.
- Save settings, favourites, recent tool IDs (never tool inputs) and window size and position between runs.
- Build the Base64 tool with every v1 feature: encode and decode, standard and URL-safe alphabets, text or file input (file picker and drag and drop), live output, Paste, Clear, Copy, Save as file, a short status line under each side, image preview when decoded data is an image, and inline errors that keep the input in place.
- Add search terms to the tool catalog, so each tool registers its name, group, summary and search terms in one place.
- Settle the "states and rules" items the design phase deferred to this tool: empty, error, working and copied states, narrow window sizes, keyboard focus, and a short written set of colour, type and spacing rules.

## Capabilities

### New Capabilities

- `app/navigation`: the sidebar, page routing (Home, Favourites, Recent, Settings, tools), favourites and recent tools, and the Home page.
- `app/search`: the search box over the app: opening and closing, matching, tabs, quick actions and keyboard use.
- `app/settings`: the Settings page, theme selection and following Windows, and what the app saves between runs (and what it never saves).
- `tools/base64`: the Base64 tool's encoding, decoding, input modes, output handling, preview and error behaviour.

### Modified Capabilities

None. There are no existing specs.

## Impact

- **Code:** `crates/swiss-tool` is largely rewritten (state, view, new page and component modules). `crates/swiss-core` gains a `base64` module (pure logic: encode, decode, detection of text, JSON and image content) and search terms in `catalog`.
- **Dependencies:** possibly `base64` (or Rune's in-tree `rune-base64`, to be decided in design), image decoding through Rune, and a small serialisation crate for the settings file. Each new crate is checked for security advisories before it is added.
- **Docs:** `docs/v1-features.md` is updated: build status, the favourites star as a design addition, and the privacy rule that recent tool IDs are saved alongside settings, favourites and window position.
- **Risk:** first real use of Rune's clipboard, file dialogs and file drop on Windows. If one does not work, the change records the gap and keeps the rest of Base64 working.
