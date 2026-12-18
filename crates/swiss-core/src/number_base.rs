//! Whole numbers from 0 to 2^128 − 1 in binary, octal, decimal and hexadecimal.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Base {
    Binary,
    Octal,
    Decimal,
    Hex,
}

impl Base {
    pub const ALL: [Base; 4] = [Base::Binary, Base::Octal, Base::Decimal, Base::Hex];

    pub fn radix(self) -> u32 {
        match self {
            Base::Binary => 2,
            Base::Octal => 8,
            Base::Decimal => 10,
            Base::Hex => 16,
        }
    }

    /// "Binary", for the field's label.
    pub fn label(self) -> &'static str {
        match self {
            Base::Binary => "Binary",
            Base::Octal => "Octal",
            Base::Decimal => "Decimal",
            Base::Hex => "Hexadecimal",
        }
    }

    /// "binary", for "is not a binary digit".
    fn digit_name(self) -> &'static str {
        match self {
            Base::Binary => "a binary",
            Base::Octal => "an octal",
            Base::Decimal => "a decimal",
            Base::Hex => "a hexadecimal",
        }
    }

    fn prefix(self) -> Option<&'static str> {
        match self {
            Base::Binary => Some("0b"),
            Base::Octal => Some("0o"),
            Base::Decimal => None,
            Base::Hex => Some("0x"),
        }
    }

    /// Digits between separators: 4 for binary and hex, 3 for decimal.
    fn group(self) -> Option<usize> {
        match self {
            Base::Binary | Base::Hex => Some(4),
            Base::Decimal => Some(3),
            Base::Octal => None,
        }
    }
}

pub const TOO_LARGE: &str = "Numbers up to 128 bits are supported.";
pub const NEGATIVE: &str = "Only whole numbers from 0 are supported.";

/// Reads `text` in `base`. `Ok(None)` when there are no digits yet.
pub fn parse(text: &str, base: Base) -> Result<Option<u128>, String> {
    let trimmed = text.trim_start();
    let skipped = text.chars().count() - trimmed.chars().count();
    if trimmed.starts_with('-') {
        return Err(NEGATIVE.into());
    }
    let (body, offset) = match base.prefix() {
        Some(p) if trimmed.len() >= 2 && trimmed[..2].eq_ignore_ascii_case(p) => {
            (&trimmed[2..], skipped + 2)
        }
        _ => (trimmed, skipped),
    };
    let mut value: u128 = 0;
    let mut any = false;
    for (i, c) in body.chars().enumerate() {
        if c == '_' || c.is_whitespace() {
            continue;
        }
        let Some(d) = c.to_digit(base.radix()) else {
            return Err(format!(
                "Character {}, `{c}`, is not {} digit.",
                offset + i + 1,
                base.digit_name()
            ));
        };
        any = true;
        value = value
            .checked_mul(base.radix() as u128)
            .and_then(|v| v.checked_add(d as u128))
            .ok_or_else(|| TOO_LARGE.to_string())?;
    }
    Ok(any.then_some(value))
}

/// `value` in `base`, in groups when `group` is on, with upper-case hex when `upper` is.
pub fn format(value: u128, base: Base, group: bool, upper: bool) -> String {
    let digits = match base {
        Base::Binary => format!("{value:b}"),
        Base::Octal => format!("{value:o}"),
        Base::Decimal => value.to_string(),
        Base::Hex if upper => format!("{value:X}"),
        Base::Hex => format!("{value:x}"),
    };
    match base.group() {
        Some(size) if group => {
            let first = match digits.len() % size {
                0 => size,
                n => n,
            };
            let mut out = String::with_capacity(digits.len() * 5 / 4);
            out.push_str(&digits[..first.min(digits.len())]);
            let mut i = first;
            while i < digits.len() {
                out.push(' ');
                out.push_str(&digits[i..i + size]);
                i += size;
            }
            out
        }
        _ => digits,
    }
}

/// "8 bits · 1 byte": the bits and bytes needed to hold `value`.
pub fn size(value: u128) -> String {
    let bits = (128 - value.leading_zeros()).max(1);
    let bytes = bits.div_ceil(8);
    format!(
        "{bits} {} · {bytes} {}",
        if bits == 1 { "bit" } else { "bits" },
        if bytes == 1 { "byte" } else { "bytes" }
    )
}

/// The base pasted text is written in: by its prefix, else decimal when it is all decimal
/// digits, else hexadecimal.
pub fn guess(text: &str) -> Base {
    let t = text.trim().to_ascii_lowercase();
    if t.starts_with("0x") {
        Base::Hex
    } else if t.starts_with("0b") {
        Base::Binary
    } else if t.starts_with("0o") {
        Base::Octal
    } else if parse(&t, Base::Decimal).is_ok() {
        Base::Decimal
    } else {
        Base::Hex
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all(v: u128) -> [String; 4] {
        Base::ALL.map(|b| format(v, b, false, true))
    }

    #[test]
    fn decimal_and_hex() {
        assert_eq!(
            all(parse("255", Base::Decimal).unwrap().unwrap()),
            ["11111111", "377", "255", "FF"]
        );
        assert_eq!(
            all(parse("1f", Base::Hex).unwrap().unwrap()),
            ["11111", "37", "31", "1F"]
        );
        assert_eq!(format(31, Base::Hex, false, false), "1f");
    }

    #[test]
    fn prefixes_and_separators() {
        assert_eq!(
            parse("0xDEAD_BEEF", Base::Hex).unwrap(),
            Some(3_735_928_559)
        );
        assert_eq!(parse("0XdeadBEEF", Base::Hex).unwrap(), Some(3_735_928_559));
        assert_eq!(parse("0b1010 1010", Base::Binary).unwrap(), Some(170));
        assert_eq!(parse("0O17", Base::Octal).unwrap(), Some(15));
        assert_eq!(parse("1 000 000", Base::Decimal).unwrap(), Some(1_000_000));
        assert_eq!(parse("0x", Base::Hex).unwrap(), None);
        assert_eq!(parse("", Base::Decimal).unwrap(), None);
    }

    #[test]
    fn largest_value() {
        let max = parse(&"f".repeat(32), Base::Hex).unwrap().unwrap();
        assert_eq!(max, u128::MAX);
        assert_eq!(
            format(max, Base::Decimal, false, true),
            "340282366920938463463374607431768211455"
        );
        assert_eq!(parse(&"f".repeat(40), Base::Hex).unwrap_err(), TOO_LARGE);
        assert_eq!(
            parse("340282366920938463463374607431768211456", Base::Decimal).unwrap_err(),
            TOO_LARGE
        );
    }

    #[test]
    fn errors() {
        assert_eq!(
            parse("102", Base::Binary).unwrap_err(),
            "Character 3, `2`, is not a binary digit."
        );
        assert_eq!(
            parse("0x1g", Base::Hex).unwrap_err(),
            "Character 4, `g`, is not a hexadecimal digit."
        );
        assert_eq!(
            parse("78", Base::Octal).unwrap_err(),
            "Character 2, `8`, is not an octal digit."
        );
        assert_eq!(parse("-5", Base::Decimal).unwrap_err(), NEGATIVE);
        assert_eq!(
            parse("0x10", Base::Decimal).unwrap_err(),
            "Character 2, `x`, is not a decimal digit."
        );
    }

    #[test]
    fn grouping_and_size() {
        let v = 3_735_928_559;
        assert_eq!(format(v, Base::Hex, true, true), "DEAD BEEF");
        assert_eq!(format(v, Base::Decimal, true, true), "3 735 928 559");
        assert_eq!(format(5, Base::Binary, true, true), "101");
        assert_eq!(format(0x1F, Base::Binary, true, true), "1 1111");
        assert_eq!(format(v, Base::Octal, true, true), "33653337357");
        assert_eq!(size(v), "32 bits · 4 bytes");
        assert_eq!(size(255), "8 bits · 1 byte");
        assert_eq!(size(256), "9 bits · 2 bytes");
        assert_eq!(size(0), "1 bit · 1 byte");
    }

    #[test]
    fn guesses() {
        assert_eq!(guess("0xff"), Base::Hex);
        assert_eq!(guess("0b101"), Base::Binary);
        assert_eq!(guess("1234"), Base::Decimal);
        assert_eq!(guess("deadbeef"), Base::Hex);
    }
}
