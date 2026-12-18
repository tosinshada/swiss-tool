//! Random passwords from chosen character types, without bias, and their strength.

use std::fmt;

use zeroize::Zeroizing;

pub const UPPER: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZ";
pub const LOWER: &str = "abcdefghijklmnopqrstuvwxyz";
pub const DIGITS: &str = "0123456789";
pub const SYMBOLS: &str = "!#$%&()*+,-./:;<=>?@[]^_{|}~";
/// Characters easily mistaken for one another.
pub const LOOK_ALIKES: &str = "Il1O0o";

pub const LENGTH: (u32, u32) = (4, 128);
pub const COUNT: (u32, u32) = (1, 50);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Options {
    pub length: u32,
    pub upper: bool,
    pub lower: bool,
    pub digits: bool,
    pub symbols: bool,
    pub avoid_look_alikes: bool,
    pub count: u32,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            length: 20,
            upper: true,
            lower: true,
            digits: true,
            symbols: true,
            avoid_look_alikes: false,
            count: 5,
        }
    }
}

impl Options {
    /// The chosen types' characters, each type on its own, less look-alikes when asked.
    pub fn types(&self) -> Vec<Vec<u8>> {
        [
            (self.upper, UPPER),
            (self.lower, LOWER),
            (self.digits, DIGITS),
            (self.symbols, SYMBOLS),
        ]
        .into_iter()
        .filter(|(on, _)| *on)
        .map(|(_, set)| {
            set.bytes()
                .filter(|b| !(self.avoid_look_alikes && LOOK_ALIKES.as_bytes().contains(b)))
                .collect()
        })
        .collect()
    }

    /// Every allowed character.
    pub fn alphabet(&self) -> Vec<u8> {
        self.types().concat()
    }
}

/// Why no passwords could be made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    NothingChosen,
    /// The system's random source failed.
    Random,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Error::NothingChosen => "Choose at least one kind of character",
            Error::Random => "The system random source failed. Try again.",
        })
    }
}

/// Unbiased random whole numbers below a bound, from the OS's cryptographic source.
struct Random {
    buffer: [u8; 256],
    used: usize,
}

impl Random {
    fn new() -> Random {
        Random {
            buffer: [0; 256],
            used: 256,
        }
    }

    fn byte(&mut self) -> Result<u8, Error> {
        if self.used == self.buffer.len() {
            getrandom::fill(&mut self.buffer).map_err(|_| Error::Random)?;
            self.used = 0;
        }
        let b = self.buffer[self.used];
        self.used += 1;
        Ok(b)
    }

    /// A number in `0..bound` (bound at most 256) by rejection sampling: bytes at or above the
    /// largest multiple of `bound` are thrown away, so every value is equally likely.
    fn below(&mut self, bound: usize) -> Result<usize, Error> {
        debug_assert!((1..=256).contains(&bound));
        let limit = 256 - 256 % bound;
        loop {
            let b = self.byte()? as usize;
            if b < limit {
                return Ok(b % bound);
            }
        }
    }

    /// A number in `0..bound` for any bound up to 65,536, from two bytes.
    fn below_wide(&mut self, bound: usize) -> Result<usize, Error> {
        if bound <= 256 {
            return self.below(bound);
        }
        let limit = 65_536 - 65_536 % bound;
        loop {
            let v = (self.byte()? as usize) << 8 | self.byte()? as usize;
            if v < limit {
                return Ok(v % bound);
            }
        }
    }
}

impl Drop for Random {
    fn drop(&mut self) {
        zeroize::Zeroize::zeroize(&mut self.buffer);
    }
}

/// Makes `options.count` passwords. Each holds at least one character of every chosen type.
pub fn generate(options: &Options) -> Result<Vec<Zeroizing<String>>, Error> {
    let types = options.types();
    if types.is_empty() {
        return Err(Error::NothingChosen);
    }
    let alphabet = options.alphabet();
    let length = options.length.clamp(LENGTH.0, LENGTH.1) as usize;
    let mut random = Random::new();
    (0..options.count.clamp(COUNT.0, COUNT.1))
        .map(|_| {
            let mut chars = Zeroizing::new(Vec::with_capacity(length));
            // One of each chosen type, then the rest from everything allowed.
            for set in &types {
                chars.push(set[random.below(set.len())?]);
            }
            while chars.len() < length {
                chars.push(alphabet[random.below(alphabet.len())?]);
            }
            // Fisher–Yates, so the required characters land anywhere.
            for i in (1..chars.len()).rev() {
                let j = random.below_wide(i + 1)?;
                chars.swap(i, j);
            }
            Ok(Zeroizing::new(
                String::from_utf8(chars.to_vec()).expect("ASCII"),
            ))
        })
        .collect()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rating {
    Weak,
    Fair,
    Strong,
    VeryStrong,
}

impl Rating {
    pub fn word(self) -> &'static str {
        match self {
            Rating::Weak => "Weak",
            Rating::Fair => "Fair",
            Rating::Strong => "Strong",
            Rating::VeryStrong => "Very strong",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Strength {
    pub bits: u32,
    pub rating: Rating,
}

impl fmt::Display for Strength {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} · {} bits", self.rating.word(), self.bits)
    }
}

/// Bits of entropy: the length times log2 of the number of allowed characters, rounded down.
pub fn strength(options: &Options) -> Option<Strength> {
    let size = options.alphabet().len();
    if size == 0 {
        return None;
    }
    let bits = (options.length as f64 * (size as f64).log2()).floor() as u32;
    let rating = match bits {
        0..50 => Rating::Weak,
        50..80 => Rating::Fair,
        80..128 => Rating::Strong,
        _ => Rating::VeryStrong,
    };
    Some(Strength { bits, rating })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alphabets() {
        assert_eq!(SYMBOLS.len(), 28);
        assert_eq!(Options::default().alphabet().len(), 90);
        let avoid = Options {
            avoid_look_alikes: true,
            ..Options::default()
        };
        assert_eq!(avoid.alphabet().len(), 84);
    }

    #[test]
    fn defaults_make_five_of_twenty() {
        let made = generate(&Options::default()).unwrap();
        assert_eq!(made.len(), 5);
        assert!(made.iter().all(|p| p.len() == 20));
    }

    #[test]
    fn every_chosen_type_is_present_in_10000_passwords() {
        let options = Options {
            length: 4,
            lower: false,
            count: 50,
            ..Options::default()
        };
        for _ in 0..200 {
            for p in generate(&options).unwrap() {
                assert_eq!(p.len(), 4);
                assert!(p.bytes().any(|b| b.is_ascii_uppercase()), "{}", *p);
                assert!(p.bytes().any(|b| b.is_ascii_digit()), "{}", *p);
                assert!(p.bytes().any(|b| SYMBOLS.as_bytes().contains(&b)), "{}", *p);
                assert!(!p.bytes().any(|b| b.is_ascii_lowercase()), "{}", *p);
            }
        }
    }

    #[test]
    fn look_alikes_never_appear_in_10000_passwords() {
        let options = Options {
            avoid_look_alikes: true,
            count: 50,
            ..Options::default()
        };
        for _ in 0..200 {
            for p in generate(&options).unwrap() {
                assert!(
                    !p.bytes().any(|b| LOOK_ALIKES.as_bytes().contains(&b)),
                    "{}",
                    *p
                );
            }
        }
    }

    /// With one type, every character is drawn uniformly (the "one of each type" rule only
    /// adds bias between types), so counts over many draws should pass a chi-squared test.
    /// For 25 degrees of freedom the 0.1% critical value is about 52.6.
    #[test]
    fn characters_are_uniform() {
        let options = Options {
            length: 128,
            count: 50,
            upper: false,
            digits: false,
            symbols: false,
            ..Options::default()
        };
        let alphabet = options.alphabet();
        let mut counts = [0u64; 256];
        let mut total = 0u64;
        for _ in 0..40 {
            for p in generate(&options).unwrap() {
                for b in p.bytes() {
                    counts[b as usize] += 1;
                    total += 1;
                }
            }
        }
        let expected = total as f64 / alphabet.len() as f64;
        let chi: f64 = alphabet
            .iter()
            .map(|&b| {
                let d = counts[b as usize] as f64 - expected;
                d * d / expected
            })
            .sum();
        assert!(chi < 52.6, "chi-squared {chi:.1} over {total} characters");
    }

    #[test]
    fn nothing_chosen() {
        let options = Options {
            upper: false,
            lower: false,
            digits: false,
            symbols: false,
            ..Options::default()
        };
        assert_eq!(generate(&options), Err(Error::NothingChosen));
        assert_eq!(
            Error::NothingChosen.to_string(),
            "Choose at least one kind of character"
        );
        assert_eq!(strength(&options), None);
    }

    #[test]
    fn strength_figures() {
        assert_eq!(
            strength(&Options::default()).unwrap().to_string(),
            "Very strong · 129 bits"
        );
        let digits = Options {
            length: 8,
            upper: false,
            lower: false,
            symbols: false,
            ..Options::default()
        };
        assert_eq!(strength(&digits).unwrap().to_string(), "Weak · 26 bits");
        let fair = Options {
            length: 8,
            ..Options::default()
        };
        assert_eq!(strength(&fair).unwrap().rating, Rating::Fair, "51 bits");
        let strong = Options {
            length: 13,
            ..Options::default()
        };
        assert_eq!(strength(&strong).unwrap().rating, Rating::Strong, "84 bits");
    }

    #[test]
    fn rejection_sampling_has_no_bias_bounds() {
        let mut r = Random::new();
        for bound in [1, 2, 7, 90, 255, 256, 300, 1000] {
            for _ in 0..200 {
                assert!(r.below_wide(bound).unwrap() < bound);
            }
        }
    }
}
