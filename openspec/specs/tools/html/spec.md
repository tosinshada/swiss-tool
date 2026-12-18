# tools/html Specification

## Purpose

The HTML entities tool encodes text so it can be placed safely in HTML, and decodes named and numeric character references back to text, offline and live as the user types.

## Requirements

### Requirement: Direction and options
The HTML entities page SHALL offer a choice of Encode and Decode, and, for Encode, an "Encode non-ASCII characters" switch. It SHALL open with Encode selected and the switch off the first time it is opened in a run, and SHALL keep the choices and the input while the app stays open. The output SHALL update as the user types or changes a choice, and SHALL have Copy and Save as file buttons.

#### Scenario: Defaults
- **WHEN** the user opens HTML entities for the first time since the app started
- **THEN** Encode is selected and Encode non-ASCII characters is off

### Requirement: Encode
Encode SHALL replace `&` with `&amp;`, `<` with `&lt;`, `>` with `&gt;`, `"` with `&quot;` and `'` with `&#39;`, and leave other characters unchanged. With Encode non-ASCII characters on, every character above U+007F SHALL also become a hexadecimal reference such as `&#xE9;`, with characters outside the Basic Multilingual Plane written as one reference, not two.

#### Scenario: Markup
- **WHEN** the input is `<a href="x">Tom & Jerry's</a>`
- **THEN** the output is `&lt;a href=&quot;x&quot;&gt;Tom &amp; Jerry&#39;s&lt;/a&gt;`

#### Scenario: Non-ASCII
- **WHEN** Encode non-ASCII characters is on and the input is `café 😀`
- **THEN** the output is `caf&#xE9; &#x1F600;`

### Requirement: Decode
Decode SHALL replace every named character reference in the HTML Standard (for example `&amp;`, `&nbsp;`, `&hellip;`), every decimal reference (`&#233;`) and every hexadecimal reference (`&#xE9;` or `&#XE9;`) with its characters, following the HTML Standard's rules for which names may omit the final `;`. A reference to code point 0, a surrogate or a value above U+10FFFF SHALL become U+FFFD. Text that looks like a reference but is not one (such as `&nope;`) SHALL be left as it is; a legacy name that the HTML Standard allows without `;` SHALL still be decoded where it begins a longer word (so `&copyx;` becomes `©x;`). The status line SHALL give the number of references decoded and, when any were left as they are, how many and the first of them.

#### Scenario: Named and numeric
- **WHEN** the input is `Tom &amp; Jerry&#39;s &lt;b&gt; &hellip; &#xE9;&#233;`
- **THEN** the output is `Tom & Jerry's <b> … éé` and the status line says 7 references were decoded

#### Scenario: Unknown name
- **WHEN** the input is `a &nope; b`
- **THEN** the output is `a &nope; b` and the status line says 1 reference was left as it is: `&nope;`

#### Scenario: Invalid code point
- **WHEN** the input is `&#0;`
- **THEN** the output is U+FFFD, the replacement character
