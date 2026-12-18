# tools/hash Specification

## Purpose

The Hash tool computes MD5, SHA-1, SHA-2 and SHA-3 digests of text and files, optionally as HMACs with a key, and checks a result against an expected value, all offline.

## Requirements

### Requirement: Input and options
The Hash page SHALL offer an input choice of Text or File, an output format choice of Hex, Hex upper case or Base64, and, for Text, a Line breaks choice of LF or CRLF. It SHALL open with Text, Hex and LF selected the first time it is opened in a run, and SHALL keep the choices, the text and the chosen file while the app stays open. Text SHALL be hashed as its UTF-8 bytes, with every line break written as the chosen Line breaks. Results SHALL update as the user types or changes a choice. With no text and no file, the results SHALL show the hint "Type text or open a file to hash it".

#### Scenario: Defaults
- **WHEN** the user opens Hash for the first time since the app started
- **THEN** Text, Hex and LF are selected and the results show the hint

#### Scenario: Line breaks
- **WHEN** the input is `a` and `b` on two lines
- **THEN** with LF the SHA-256 is `7e18f737311b2dc3b2f269dd78396b0351f14fb66efa879f768cb23181883c78`, and with CRLF it is `18745f36a05e29072709042d6062ce54f1b08ff36c27ba80c39f81fb010c8ce2`

### Requirement: Algorithms
The results SHALL list, in this order, MD5, SHA-1, SHA-224, SHA-256, SHA-384, SHA-512, SHA3-224, SHA3-256, SHA3-384 and SHA3-512, all computed at once, each with its value and a Copy button. MD5 and SHA-1 SHALL carry a note that they are not safe for security use and are only suitable as checksums.

#### Scenario: Known values
- **WHEN** the input is `abc`
- **THEN** MD5 is `900150983cd24fb0d6963f7d28e17f72`, SHA-1 is `a9993e364706816aba3e25717850c26c9cd0d89d`, SHA-256 is `ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad` and SHA3-256 is `3a985da74fe225b2045c172d6bd390bd855f086e3e9d525b46bfe24511431532`

#### Scenario: Base64 output
- **WHEN** the input is `abc` and Base64 is selected
- **THEN** SHA-256 is `ungWv48Bz+pBQUDeXa4iI7ADYaOWF3qctBD/YfIAFa0=`

### Requirement: HMAC
The page SHALL have an optional HMAC key field, hidden as typed with a Show button, and a key format choice of Text, Hex or Base64 (Text by default). When the key is not empty, every result SHALL be the HMAC with that key (RFC 2104) and the results heading SHALL say "HMAC". A key that is not valid in the chosen format SHALL give an error beside the key field. The key SHALL be kept in memory only and never saved.

#### Scenario: RFC 4231 test case 2
- **WHEN** the key is `Jefe` as Text and the input is `what do ya want for nothing?`
- **THEN** the HMAC-SHA-256 result is `5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843`

#### Scenario: Bad hex key
- **WHEN** the key format is Hex and the key is `xyz`
- **THEN** an error beside the key field says it is not valid hex, and the results are cleared

### Requirement: Compare with an expected value
The page SHALL have an Expected field. It SHALL accept a hex value in either case, ignoring spaces and colons, or a Base64 value. When it equals one of the results, that row SHALL be marked "Matches" and the field SHALL say which algorithm matched. When it has the length of one or more algorithms but equals none, the field SHALL say it matches none of them, naming those algorithms. Any other value SHALL be reported as not a hash of any listed algorithm.

#### Scenario: Match
- **WHEN** the input is `abc` and Expected is `BA:78:16:BF:8F:01:CF:EA:41:41:40:DE:5D:AE:22:23:B0:03:61:A3:96:17:7A:9C:B4:10:FF:61:F2:00:15:AD`
- **THEN** the SHA-256 row is marked "Matches" and the field says it matches SHA-256

#### Scenario: No match
- **WHEN** Expected is 64 hex digits that equal no result
- **THEN** the field says it matches neither SHA-256 nor SHA3-256

### Requirement: Files
With File input, the page SHALL offer Open file and accept a dropped file, and SHALL show the file's name and size. Files of any size SHALL be hashed in the background without loading the whole file into memory, keeping the window responsive. Files that take more than one second SHALL show progress as a percentage and a Cancel button. Opening another file or choosing Cancel SHALL stop the earlier work. A file that cannot be read SHALL give an error that names it, and the earlier results SHALL be cleared.

#### Scenario: Open a file
- **WHEN** the user opens a 3-byte file containing `abc`
- **THEN** the results equal those for the text `abc`, and the file's name and `3 bytes` are shown

#### Scenario: Large file
- **WHEN** the user opens a 2 GB file
- **THEN** the page shows progress and stays responsive, and the results appear when hashing finishes

#### Scenario: Several files dropped
- **WHEN** the user drops two files
- **THEN** the first is hashed and a note says only one file is hashed at a time
