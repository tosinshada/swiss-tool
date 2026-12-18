# tools/uuid Specification

## Purpose

The UUID tool creates UUID v4, UUID v7 and ULID identifiers, one or many at once, and inspects an existing identifier to show its kind, version, variant and the time it was made.

## Requirements

### Requirement: Modes
The UUID page SHALL offer a choice of Generate and Inspect. It SHALL open in Generate the first time it is opened in a run, and SHALL keep the mode, options and inspected input while the app stays open.

#### Scenario: Default mode
- **WHEN** the user opens UUID for the first time since the app started
- **THEN** Generate is selected, with one UUID v4 already made

### Requirement: Generate
Generate SHALL offer a Type choice of UUID v4, UUID v7 and ULID (UUID v4 by default), a How many field from 1 to 1,000 (1 by default), an Upper case switch (off for UUIDs, on for ULIDs), and, for UUIDs, a Hyphens switch (on by default). IDs SHALL be made when the page opens, when an option changes, and when the user chooses Generate again. They SHALL be listed one per line in a read-only monospace box with Copy all and Save as file buttons, and each single ID SHALL also be copyable.
- **UUID v4** SHALL follow RFC 9562, with 122 random bits from the OS's cryptographic random source.
- **UUID v7** SHALL follow RFC 9562, with the current Unix time in milliseconds in the first 48 bits.
- **ULID** SHALL follow the ULID specification: 48 bits of Unix milliseconds then 80 random bits, written as 26 Crockford Base32 characters.
Within one batch, UUID v7 and ULID values SHALL be strictly increasing, so they sort in the order they were made.

#### Scenario: v4 format
- **WHEN** the type is UUID v4
- **THEN** each ID matches `xxxxxxxx-xxxx-4xxx-Nxxx-xxxxxxxxxxxx` in lower-case hex, where `N` is `8`, `9`, `a` or `b`

#### Scenario: Bulk v7 in order
- **WHEN** the type is UUID v7 and How many is 1,000
- **THEN** 1,000 distinct IDs are listed, each version 7, and sorting them as text does not change their order

#### Scenario: Without hyphens, upper case
- **WHEN** the type is UUID v4, Hyphens is off and Upper case is on
- **THEN** each ID is 32 upper-case hex digits

#### Scenario: ULID
- **WHEN** the type is ULID
- **THEN** each ID is 26 characters from `0123456789ABCDEFGHJKMNPQRSTVWXYZ`

### Requirement: Inspect
Inspect SHALL accept a UUID in any case, with or without hyphens, braces or a `urn:uuid:` prefix, or a ULID in either case. It SHALL show: the kind (UUID or ULID), the canonical form, and for UUIDs the version (1 to 8) and variant (RFC 9562, NCS, Microsoft or reserved). For UUID versions 1, 6 and 7 and for ULIDs, it SHALL show the time the ID was made in UTC and relative to now. The nil UUID (all zeros) and max UUID (all `f`) SHALL be named as such. Each result SHALL have a Copy button.

#### Scenario: Inspect a v7
- **WHEN** the input is `017F22E2-79B0-7CC3-98C4-DC0C0C07398F`
- **THEN** the page shows UUID, version 7, variant RFC 9562, canonical form `017f22e2-79b0-7cc3-98c4-dc0c0c07398f`, and the time 22 Feb 2022, 19:22:22 UTC

#### Scenario: Inspect a v4
- **WHEN** the input is `{919108F7-52D1-4320-9BAC-F847DB4148A8}`
- **THEN** the page shows UUID, version 4, variant RFC 9562, and says this version holds no time

#### Scenario: Inspect a ULID
- **WHEN** the input is `01ARYZ6S41TSV4RRFFQ69G5FAV`
- **THEN** the page shows ULID and the time 30 Jul 2016, 22:36:16.385 UTC

#### Scenario: Nil
- **WHEN** the input is `00000000-0000-0000-0000-000000000000`
- **THEN** the page names it the nil UUID

#### Scenario: Not an ID
- **WHEN** the input is `919108f7-52d1-4320-9bac`
- **THEN** an error beside the input says a UUID has 32 hex digits and this has 20, and the input stays as typed
