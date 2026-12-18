use super::*;

fn decode_str(input: &str, alphabet: Alphabet) -> Result<String, DecodeError> {
    decode(input, alphabet).map(|bytes| String::from_utf8(bytes).expect("UTF-8"))
}

#[test]
fn encodes_the_rfc_4648_test_vectors() {
    let vectors = [
        ("", ""),
        ("f", "Zg=="),
        ("fo", "Zm8="),
        ("foo", "Zm9v"),
        ("foob", "Zm9vYg=="),
        ("fooba", "Zm9vYmE="),
        ("foobar", "Zm9vYmFy"),
    ];
    for (plain, encoded) in vectors {
        assert_eq!(encode(plain.as_bytes(), Alphabet::Standard), encoded);
        assert_eq!(
            decode_str(encoded, Alphabet::Standard).as_deref(),
            Ok(plain)
        );
    }
}

#[test]
fn url_safe_uses_dash_and_underscore_without_padding() {
    assert_eq!(encode("ü?>".as_bytes(), Alphabet::UrlSafe), "w7w_Pg");
    assert_eq!(encode("ü?>".as_bytes(), Alphabet::Standard), "w7w/Pg==");
    assert_eq!(encode(b"fo", Alphabet::UrlSafe), "Zm8");
}

#[test]
fn encodes_non_ascii_text_as_utf_8() {
    assert_eq!(encode("héllo".as_bytes(), Alphabet::Standard), "aMOpbGxv");
}

#[test]
fn decode_ignores_whitespace_anywhere() {
    assert_eq!(
        decode_str("Zm9v\nYmFy", Alphabet::Standard).as_deref(),
        Ok("foobar")
    );
    assert_eq!(
        decode_str("  Zm 9v\r\n\tYm Fy  ", Alphabet::Standard).as_deref(),
        Ok("foobar")
    );
}

#[test]
fn decode_accepts_missing_padding() {
    assert_eq!(decode_str("Zm8", Alphabet::Standard).as_deref(), Ok("fo"));
    assert_eq!(decode_str("Zg", Alphabet::Standard).as_deref(), Ok("f"));
}

#[test]
fn decode_accepts_url_safe_input_with_or_without_padding() {
    assert_eq!(decode("-_8", Alphabet::UrlSafe), Ok(vec![0xfb, 0xff]));
    assert_eq!(decode("-_8=", Alphabet::UrlSafe), Ok(vec![0xfb, 0xff]));
}

#[test]
fn decode_ignores_unused_bits_in_the_last_character() {
    // `Zm9=` sets bits a canonical encoder leaves clear; it still means "fo".
    assert_eq!(decode_str("Zm9=", Alphabet::Standard).as_deref(), Ok("fo"));
}

#[test]
fn invalid_character_is_named_with_its_position() {
    let err = decode("Zm9v$mFy", Alphabet::Standard).unwrap_err();
    assert_eq!(
        err,
        DecodeError::InvalidCharacter {
            position: 5,
            ch: '$'
        }
    );
    assert_eq!(err.to_string(), "Character 5, `$`, is not valid Base64.");
}

#[test]
fn positions_count_whitespace_and_characters_not_bytes() {
    let err = decode("é\nZm$", Alphabet::Standard).unwrap_err();
    assert_eq!(
        err,
        DecodeError::InvalidCharacter {
            position: 1,
            ch: 'é'
        }
    );
    let err = decode("Zm\n9v!", Alphabet::Standard).unwrap_err();
    assert_eq!(
        err,
        DecodeError::InvalidCharacter {
            position: 6,
            ch: '!'
        }
    );
}

#[test]
fn control_characters_are_escaped_in_messages() {
    let err = decode("Zm\u{7}v", Alphabet::Standard).unwrap_err();
    assert_eq!(
        err.to_string(),
        "Character 3, `\\u{7}`, is not valid Base64."
    );
}

#[test]
fn url_safe_input_in_standard_suggests_switching() {
    let err = decode("-_8", Alphabet::Standard).unwrap_err();
    assert_eq!(
        err,
        DecodeError::WrongAlphabet {
            suggested: Alphabet::UrlSafe
        }
    );
    assert_eq!(err.to_string(), "This looks like URL-safe Base64.");
}

#[test]
fn standard_input_in_url_safe_suggests_switching() {
    let err = decode("w7w/Pg==", Alphabet::UrlSafe).unwrap_err();
    assert_eq!(
        err,
        DecodeError::WrongAlphabet {
            suggested: Alphabet::Standard
        }
    );
}

#[test]
fn one_leftover_character_is_incomplete() {
    let err = decode("Zm9vY", Alphabet::Standard).unwrap_err();
    assert_eq!(err, DecodeError::Incomplete);
    assert_eq!(
        err.to_string(),
        "The input is incomplete or has one character too many."
    );
}

#[test]
fn padding_errors() {
    assert_eq!(
        decode("Zm=9v", Alphabet::Standard),
        Err(DecodeError::MisplacedPadding { position: 3 })
    );
    assert_eq!(
        decode("Zm9v=", Alphabet::Standard),
        Err(DecodeError::BadPadding)
    );
    assert_eq!(
        decode("Zg===", Alphabet::Standard),
        Err(DecodeError::BadPadding)
    );
}

#[test]
fn empty_input_decodes_to_nothing() {
    assert_eq!(decode("", Alphabet::Standard), Ok(Vec::new()));
    assert_eq!(decode(" \n", Alphabet::Standard), Ok(Vec::new()));
    assert!(!is_valid("", Alphabet::Standard));
    assert!(is_valid("Zm9v", Alphabet::Standard));
    assert!(!is_valid("Zm9v$", Alphabet::Standard));
}

#[test]
fn round_trips_every_byte_value_in_both_alphabets() {
    let bytes: Vec<u8> = (0..=255).collect();
    for alphabet in [Alphabet::Standard, Alphabet::UrlSafe] {
        for len in 0..=bytes.len() {
            let encoded = encode(&bytes[..len], alphabet);
            assert_eq!(decode(&encoded, alphabet).as_deref(), Ok(&bytes[..len]));
        }
    }
}

#[test]
fn inspect_recognises_text_and_json() {
    assert_eq!(inspect(b"hello\tworld\r\n"), Content::Text { json: false });
    assert_eq!(
        inspect(br#"{"region": "eu-west-2", "retries": 3}"#),
        Content::Text { json: true }
    );
    assert_eq!(inspect(b"  [1, 2, 3]\n"), Content::Text { json: true });
    assert_eq!(inspect(b"{not json"), Content::Text { json: false });
    assert_eq!(inspect(b"42"), Content::Text { json: false });
    assert_eq!(inspect(b""), Content::Text { json: false });
}

#[test]
fn inspect_recognises_image_signatures() {
    assert_eq!(
        inspect(b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR"),
        Content::Image(ImageFormat::Png)
    );
    assert_eq!(
        inspect(&[0xFF, 0xD8, 0xFF, 0xE0, 0, 0x10]),
        Content::Image(ImageFormat::Jpeg)
    );
    assert_eq!(inspect(b"GIF89a\x01\0"), Content::Image(ImageFormat::Gif));
    assert_eq!(
        inspect(b"RIFF\x24\0\0\0WEBPVP8 "),
        Content::Image(ImageFormat::Webp)
    );
}

#[test]
fn truncated_signatures_are_not_images() {
    assert_eq!(inspect(b"\x89PNG"), Content::Binary);
    // Too short to hold `WEBP`, and its NUL bytes make it binary rather than text.
    assert_eq!(inspect(b"RIFF\x24\0\0\0WEB"), Content::Binary);
}

#[test]
fn inspect_recognises_binary() {
    assert_eq!(inspect(&[0, 1, 2, 3, 255]), Content::Binary);
    assert_eq!(inspect(b"text with a \x1b escape"), Content::Binary);
    assert_eq!(inspect(&[0xC3]), Content::Binary);
}

#[test]
fn hex_dump_shows_offsets_hex_and_ascii() {
    let dump = hex_dump(b"\x89PNG\r\n\x1a\n0123456789", 256);
    let lines: Vec<&str> = dump.lines().collect();
    assert_eq!(
        lines[0],
        "00000000  89 50 4e 47 0d 0a 1a 0a  30 31 32 33 34 35 36 37  |.PNG....01234567|"
    );
    assert_eq!(
        lines[1],
        "00000010  38 39                                             |89|"
    );
}

#[test]
fn hex_dump_stops_at_the_limit() {
    let bytes = vec![0u8; 1000];
    assert_eq!(hex_dump(&bytes, 256).lines().count(), 16);
}

#[test]
fn suggested_names() {
    let png = Content::Image(ImageFormat::Png);
    let text = Content::Text { json: false };
    let json = Content::Text { json: true };
    assert_eq!(suggested_name(true, text, None), "encoded.txt");
    assert_eq!(
        suggested_name(true, text, Some("photo.png")),
        "photo.png.b64.txt"
    );
    assert_eq!(suggested_name(false, png, None), "decoded.png");
    assert_eq!(suggested_name(false, json, None), "decoded.json");
    assert_eq!(suggested_name(false, Content::Binary, None), "decoded.bin");
    assert_eq!(
        suggested_name(false, png, Some("photo.png.b64")),
        "photo.png"
    );
    assert_eq!(suggested_name(false, png, Some("data.txt")), "data.png");
    assert_eq!(suggested_name(false, png, Some("data.B64.TXT")), "data.png");
    assert_eq!(suggested_name(false, text, Some("notes.txt")), "notes.txt");
    assert_eq!(suggested_name(false, png, Some("Grüße.b64")), "Grüße.png");
    assert_eq!(suggested_name(false, png, Some(".b64")), ".b64.png");
}
