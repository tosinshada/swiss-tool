# tools/url Specification

## Purpose

The URL tool percent-encodes and decodes text and splits a URL into its parts, with the query parameters decoded in a table, all offline and live as the user types.

## Requirements

### Requirement: Modes
The URL page SHALL offer a choice of Encode, Decode and Parts, and a "Form encoding" switch that applies to Encode and Decode. It SHALL open with Encode selected and Form encoding off the first time it is opened in a run, and SHALL keep the choices and the input while the app stays open. Results SHALL update as the user types or changes a choice, and the output SHALL have a Copy button.

#### Scenario: Defaults
- **WHEN** the user opens URL for the first time since the app started
- **THEN** Encode is selected, Form encoding is off and the input is empty

### Requirement: Encode
Encode SHALL percent-encode the UTF-8 bytes of every character except the unreserved characters `A`–`Z`, `a`–`z`, `0`–`9`, `-`, `.`, `_` and `~` (RFC 3986), using upper-case hex. With Form encoding on, a space SHALL become `+` instead of `%20`.

#### Scenario: Reserved and non-ASCII characters
- **WHEN** the input is `a b&c=d/é`
- **THEN** the output is `a%20b%26c%3Dd%2F%C3%A9`

#### Scenario: Form encoding
- **WHEN** Form encoding is on and the input is `a b`
- **THEN** the output is `a+b`

### Requirement: Decode
Decode SHALL turn each `%` followed by two hex digits (either case) into its byte and leave other characters unchanged, then read the result as UTF-8. With Form encoding on, `+` SHALL become a space. A `%` not followed by two hex digits, or bytes that are not valid UTF-8, SHALL give an error beside the input that names the position, and the input SHALL stay as typed.

#### Scenario: Decode
- **WHEN** the input is `a%20b%26c%3Dd%2F%C3%A9`
- **THEN** the output is `a b&c=d/é`

#### Scenario: Plus kept without form encoding
- **WHEN** Form encoding is off and the input is `a+b`
- **THEN** the output is `a+b`

#### Scenario: Broken escape
- **WHEN** the input is `100%`
- **THEN** the error says the `%` at character 4 is not followed by two hex digits

#### Scenario: Not UTF-8
- **WHEN** the input is `%C3%28`
- **THEN** the error says the decoded bytes are not valid UTF-8 text, starting at character 1

### Requirement: Parts
Parts SHALL parse the input as an absolute URL following the WHATWG URL Standard and list its parts: scheme, username, password, host, port, path, query and fragment. Parts that are absent SHALL be shown as "None", and a port left out SHALL show the scheme's default port marked "(default)". A password SHALL be hidden until the user chooses Show. Each part SHALL have its own Copy button. Input that is not an absolute URL SHALL give an error that suggests adding a scheme such as `https://`.

#### Scenario: Full URL
- **WHEN** the input is `https://ana@api.example.com:8443/v1/items?id=42&tag=a%20b&tag=c#top`
- **THEN** the parts are scheme `https`, username `ana`, password None, host `api.example.com`, port `8443`, path `/v1/items`, query `id=42&tag=a%20b&tag=c` and fragment `top`

#### Scenario: Default port
- **WHEN** the input is `https://example.com/`
- **THEN** the port shows `443 (default)`

#### Scenario: Not a full URL
- **WHEN** the input is `example.com/path`
- **THEN** the error says this is not a full URL and suggests adding a scheme such as `https://`

### Requirement: Query parameters
Under the parts, Parts SHALL show the query parameters as a table of names and values, in the order they appear, keeping repeated names, decoded with form decoding (`+` as a space, then percent-decoding). A parameter without `=` SHALL have an empty value. Each value SHALL have a Copy button. With no query, the table SHALL say "No query parameters".

#### Scenario: Repeated parameters
- **WHEN** the input is `https://api.example.com/v1/items?id=42&tag=a%20b&tag=c+d&flag`
- **THEN** the table lists `id` = `42`, `tag` = `a b`, `tag` = `c d` and `flag` with an empty value, in that order
