# tools/number-base Specification

## Purpose

The Number base tool converts whole numbers between binary, octal, decimal and hexadecimal, so a value typed in any one base can be read and copied in the others.

## Requirements

### Requirement: Four linked fields
The page SHALL have four labelled fields, Binary, Octal, Decimal and Hexadecimal, each with a Copy button. Typing in any field SHALL update the other three as the user types. The fields SHALL be kept while the app stays open. Clearing a field SHALL clear all four.

#### Scenario: Type decimal
- **WHEN** the user types `255` in Decimal
- **THEN** Binary shows `11111111`, Octal shows `377` and Hexadecimal shows `FF`

#### Scenario: Type hexadecimal
- **WHEN** the user types `1f` in Hexadecimal
- **THEN** Decimal shows `31`, Binary shows `11111` and Octal shows `37`

### Requirement: Accepted input
Each field SHALL accept its own digits and, optionally, its prefix (`0b`, `0o` or `0x`, either case). Underscores and spaces between digits SHALL be ignored. Hexadecimal digits SHALL be accepted in either case. Values from 0 to 2^128 − 1 SHALL be supported.

#### Scenario: Prefix and separators
- **WHEN** the user types `0xDEAD_BEEF` in Hexadecimal
- **THEN** Decimal shows `3735928559`

#### Scenario: Largest value
- **WHEN** the user types `ffffffffffffffffffffffffffffffff` in Hexadecimal
- **THEN** Decimal shows `340282366920938463463374607431768211455`

### Requirement: Errors
A character that is not a digit of the field's base SHALL give an error beside that field naming the character and its position, and the other fields SHALL be cleared, with the typed input left as it is. A value above 2^128 − 1 SHALL give an error saying numbers up to 128 bits are supported. A minus sign SHALL give an error saying only whole numbers from 0 are supported.

#### Scenario: Wrong digit
- **WHEN** the user types `102` in Binary
- **THEN** the error says character 3, `2`, is not a binary digit, and the other fields are empty

#### Scenario: Too large
- **WHEN** the user types a 40-digit hexadecimal number
- **THEN** the error says numbers up to 128 bits are supported

#### Scenario: Negative
- **WHEN** the user types `-5` in Decimal
- **THEN** the error says only whole numbers from 0 are supported

### Requirement: Display options
The page SHALL offer a Group digits switch (off by default) that shows binary and hexadecimal in groups of four digits and decimal in groups of three, separated by spaces, and an Upper case hex switch (on by default). Copy SHALL copy the value with or without grouping as shown. A status line SHALL give the number of bits and bytes needed ("8 bits · 1 byte").

#### Scenario: Grouping
- **WHEN** Group digits is on and Decimal is `3735928559`
- **THEN** Hexadecimal shows `DEAD BEEF`, Decimal shows `3 735 928 559` and the status says "32 bits · 4 bytes"
