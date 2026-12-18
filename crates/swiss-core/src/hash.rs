//! Message digests (MD5, SHA-1, SHA-2, SHA-3) of text and files, optionally as HMACs, all fed
//! from one loop, and comparison with an expected value.

use std::fmt;
use std::io::{self, Read};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use hmac::{KeyInit, Mac, SimpleHmac};
use sha2::Digest;

use crate::base64::{self as b64, Alphabet};

/// The algorithms, in the order the page lists them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Algorithm {
    Md5,
    Sha1,
    Sha224,
    Sha256,
    Sha384,
    Sha512,
    Sha3_224,
    Sha3_256,
    Sha3_384,
    Sha3_512,
}

impl Algorithm {
    pub const ALL: [Algorithm; 10] = [
        Algorithm::Md5,
        Algorithm::Sha1,
        Algorithm::Sha224,
        Algorithm::Sha256,
        Algorithm::Sha384,
        Algorithm::Sha512,
        Algorithm::Sha3_224,
        Algorithm::Sha3_256,
        Algorithm::Sha3_384,
        Algorithm::Sha3_512,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Algorithm::Md5 => "MD5",
            Algorithm::Sha1 => "SHA-1",
            Algorithm::Sha224 => "SHA-224",
            Algorithm::Sha256 => "SHA-256",
            Algorithm::Sha384 => "SHA-384",
            Algorithm::Sha512 => "SHA-512",
            Algorithm::Sha3_224 => "SHA3-224",
            Algorithm::Sha3_256 => "SHA3-256",
            Algorithm::Sha3_384 => "SHA3-384",
            Algorithm::Sha3_512 => "SHA3-512",
        }
    }

    /// The digest's length in bytes.
    pub fn digest_len(self) -> usize {
        match self {
            Algorithm::Md5 => 16,
            Algorithm::Sha1 => 20,
            Algorithm::Sha224 | Algorithm::Sha3_224 => 28,
            Algorithm::Sha256 | Algorithm::Sha3_256 => 32,
            Algorithm::Sha384 | Algorithm::Sha3_384 => 48,
            Algorithm::Sha512 | Algorithm::Sha3_512 => 64,
        }
    }

    /// MD5 and SHA-1 are broken for security use and fit only as checksums.
    pub fn insecure(self) -> bool {
        matches!(self, Algorithm::Md5 | Algorithm::Sha1)
    }

    fn hasher(self, key: Option<&[u8]>) -> Box<dyn Hasher> {
        fn plain<D: Digest + Send + 'static>() -> Box<dyn Hasher> {
            Box::new(Plain(D::new()))
        }
        fn keyed<D>(key: &[u8]) -> Box<dyn Hasher>
        where
            D: Digest + hmac::digest::common::BlockSizeUser + Clone + Send + 'static,
        {
            Box::new(Keyed(
                <SimpleHmac<D> as KeyInit>::new_from_slice(key)
                    .expect("HMAC takes keys of any length"),
            ))
        }
        macro_rules! pick {
            ($d:ty) => {
                match key {
                    Some(key) => keyed::<$d>(key),
                    None => plain::<$d>(),
                }
            };
        }
        match self {
            Algorithm::Md5 => pick!(md5::Md5),
            Algorithm::Sha1 => pick!(sha1::Sha1),
            Algorithm::Sha224 => pick!(sha2::Sha224),
            Algorithm::Sha256 => pick!(sha2::Sha256),
            Algorithm::Sha384 => pick!(sha2::Sha384),
            Algorithm::Sha512 => pick!(sha2::Sha512),
            Algorithm::Sha3_224 => pick!(sha3::Sha3_224),
            Algorithm::Sha3_256 => pick!(sha3::Sha3_256),
            Algorithm::Sha3_384 => pick!(sha3::Sha3_384),
            Algorithm::Sha3_512 => pick!(sha3::Sha3_512),
        }
    }
}

trait Hasher: Send {
    fn update(&mut self, data: &[u8]);
    fn finish(self: Box<Self>) -> Vec<u8>;
}

struct Plain<D>(D);

impl<D: Digest + Send> Hasher for Plain<D> {
    fn update(&mut self, data: &[u8]) {
        Digest::update(&mut self.0, data);
    }
    fn finish(self: Box<Self>) -> Vec<u8> {
        self.0.finalize().to_vec()
    }
}

struct Keyed<M>(M);

impl<M: Mac + Send> Hasher for Keyed<M> {
    fn update(&mut self, data: &[u8]) {
        Mac::update(&mut self.0, data);
    }
    fn finish(self: Box<Self>) -> Vec<u8> {
        self.0.finalize().into_bytes().to_vec()
    }
}

/// Every algorithm at once, fed the same bytes.
pub struct Hashers {
    hashers: Vec<Box<dyn Hasher>>,
    keyed: bool,
}

impl Hashers {
    /// With `key`, each result is the HMAC (RFC 2104) with that key.
    pub fn new(key: Option<&[u8]>) -> Hashers {
        Hashers {
            hashers: Algorithm::ALL.iter().map(|a| a.hasher(key)).collect(),
            keyed: key.is_some(),
        }
    }

    pub fn update(&mut self, data: &[u8]) {
        for h in &mut self.hashers {
            h.update(data);
        }
    }

    pub fn finish(self) -> Results {
        Results {
            keyed: self.keyed,
            digests: Algorithm::ALL
                .iter()
                .zip(self.hashers)
                .map(|(&a, h)| (a, h.finish()))
                .collect(),
        }
    }
}

/// Every algorithm's digest, in [`Algorithm::ALL`] order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Results {
    /// The digests are HMACs.
    pub keyed: bool,
    pub digests: Vec<(Algorithm, Vec<u8>)>,
}

impl Results {
    pub fn get(&self, algorithm: Algorithm) -> &[u8] {
        self.digests
            .iter()
            .find(|(a, _)| *a == algorithm)
            .map(|(_, d)| d.as_slice())
            .unwrap_or_default()
    }
}

/// How text's line breaks are written before hashing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LineBreaks {
    #[default]
    Lf,
    CrLf,
}

/// Hashes text as UTF-8, with every line break (`\r\n`, `\n` or `\r`) written as `breaks`.
pub fn hash_text(text: &str, breaks: LineBreaks, key: Option<&[u8]>) -> Results {
    let mut h = Hashers::new(key);
    let newline: &[u8] = match breaks {
        LineBreaks::Lf => b"\n",
        LineBreaks::CrLf => b"\r\n",
    };
    let bytes = text.as_bytes();
    let mut start = 0;
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'\n' | b'\r' => {
                h.update(&bytes[start..i]);
                h.update(newline);
                i += if bytes[i] == b'\r' && bytes.get(i + 1) == Some(&b'\n') {
                    2
                } else {
                    1
                };
                start = i;
            }
            _ => i += 1,
        }
    }
    h.update(&bytes[start..]);
    h.finish()
}

/// The size of each read when hashing a file.
pub const BUFFER: usize = 1 << 20;

/// Hashes everything `reader` gives, a buffer at a time, adding each read's length to
/// `progress`. Returns `None` once `cancel` is set.
pub fn hash_reader(
    mut reader: impl Read,
    key: Option<&[u8]>,
    progress: &AtomicU64,
    cancel: &AtomicBool,
) -> io::Result<Option<Results>> {
    let mut h = Hashers::new(key);
    let mut buffer = vec![0u8; BUFFER];
    loop {
        if cancel.load(Ordering::Relaxed) {
            return Ok(None);
        }
        let n = match reader.read(&mut buffer) {
            Ok(0) => break,
            Ok(n) => n,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        };
        h.update(&buffer[..n]);
        progress.fetch_add(n as u64, Ordering::Relaxed);
    }
    Ok(Some(h.finish()))
}

/// How results are written.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Format {
    #[default]
    Hex,
    HexUpper,
    Base64,
}

pub fn format(bytes: &[u8], format: Format) -> String {
    match format {
        Format::Hex => hex(bytes, false),
        Format::HexUpper => hex(bytes, true),
        Format::Base64 => b64::encode(bytes, Alphabet::Standard),
    }
}

fn hex(bytes: &[u8], upper: bool) -> String {
    let digits: &[u8; 16] = if upper {
        b"0123456789ABCDEF"
    } else {
        b"0123456789abcdef"
    };
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(digits[(b >> 4) as usize] as char);
        out.push(digits[(b & 15) as usize] as char);
    }
    out
}

/// Hex digits to bytes; `None` unless every character is a hex digit and there is an even
/// number of them.
pub fn from_hex(text: &str) -> Option<Vec<u8>> {
    let text = text.as_bytes();
    if !text.len().is_multiple_of(2) {
        return None;
    }
    text.chunks(2)
        .map(|pair| {
            let hi = (pair[0] as char).to_digit(16)?;
            let lo = (pair[1] as char).to_digit(16)?;
            Some((hi << 4 | lo) as u8)
        })
        .collect()
}

/// How an HMAC key is written.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum KeyFormat {
    #[default]
    Text,
    Hex,
    Base64,
}

/// Why a key could not be read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyError {
    NotHex,
    NotBase64,
}

impl fmt::Display for KeyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            KeyError::NotHex => {
                "The key is not valid hex. Use the digits 0–9 and a–f, two for each byte."
            }
            KeyError::NotBase64 => "The key is not valid Base64.",
        })
    }
}

/// The key's bytes. Spaces in hex keys are ignored.
pub fn key_bytes(key: &str, format: KeyFormat) -> Result<Vec<u8>, KeyError> {
    match format {
        KeyFormat::Text => Ok(key.as_bytes().to_vec()),
        KeyFormat::Hex => {
            let compact: String = key.chars().filter(|c| !c.is_whitespace()).collect();
            from_hex(&compact).ok_or(KeyError::NotHex)
        }
        KeyFormat::Base64 => b64::decode(key, Alphabet::Standard)
            .or_else(|_| b64::decode(key, Alphabet::UrlSafe))
            .map_err(|_| KeyError::NotBase64),
    }
}

/// What the Expected field says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Comparison {
    Empty,
    Matches(Algorithm),
    /// The right length for these algorithms, but equal to none of them.
    NoMatch(Vec<Algorithm>),
    /// Not a hash of any listed algorithm.
    NotAHash,
}

impl fmt::Display for Comparison {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Comparison::Empty => Ok(()),
            Comparison::Matches(a) => write!(f, "Matches {}.", a.name()),
            Comparison::NoMatch(algorithms) => {
                let names: Vec<&str> = algorithms.iter().map(|a| a.name()).collect();
                match names.as_slice() {
                    [one] => write!(f, "Does not match {one}."),
                    [a, b] => write!(f, "Matches neither {a} nor {b}."),
                    _ => write!(f, "Matches none of {}.", names.join(", ")),
                }
            }
            Comparison::NotAHash => {
                f.write_str("This is not a hash from any of the algorithms listed.")
            }
        }
    }
}

/// The bytes an expected value stands for: hex (either case, spaces and colons ignored) or
/// Base64. Hex is tried first.
pub fn expected_bytes(expected: &str) -> Vec<Vec<u8>> {
    let compact: String = expected
        .chars()
        .filter(|c| !c.is_whitespace() && *c != ':')
        .collect();
    let mut readings = Vec::new();
    if let Some(bytes) = from_hex(&compact) {
        readings.push(bytes);
    }
    if let Ok(bytes) = b64::decode(&compact, Alphabet::Standard)
        .or_else(|_| b64::decode(&compact, Alphabet::UrlSafe))
    {
        readings.push(bytes);
    }
    readings
}

/// Compares `expected` with each result in constant time.
pub fn compare(expected: &str, results: &Results) -> Comparison {
    if expected.trim().is_empty() {
        return Comparison::Empty;
    }
    let readings = expected_bytes(expected);
    for bytes in &readings {
        if let Some((a, _)) = results
            .digests
            .iter()
            .find(|(_, d)| constant_time_eq(d, bytes))
        {
            return Comparison::Matches(*a);
        }
    }
    for bytes in &readings {
        let same_length: Vec<Algorithm> = Algorithm::ALL
            .into_iter()
            .filter(|a| a.digest_len() == bytes.len())
            .collect();
        if !same_length.is_empty() {
            return Comparison::NoMatch(same_length);
        }
    }
    Comparison::NotAHash
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

/// Whether `text` looks like a digest: 32, 40, 56, 64, 96 or 128 hex digits.
pub fn looks_like_hash(text: &str) -> bool {
    let t = text.trim();
    matches!(t.len(), 32 | 40 | 56 | 64 | 96 | 128) && t.bytes().all(|b| b.is_ascii_hexdigit())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex_of(results: &Results, a: Algorithm) -> String {
        format(results.get(a), Format::Hex)
    }

    #[test]
    fn known_values() {
        let r = hash_text("abc", LineBreaks::Lf, None);
        assert_eq!(
            hex_of(&r, Algorithm::Md5),
            "900150983cd24fb0d6963f7d28e17f72"
        );
        assert_eq!(
            hex_of(&r, Algorithm::Sha1),
            "a9993e364706816aba3e25717850c26c9cd0d89d"
        );
        assert_eq!(
            hex_of(&r, Algorithm::Sha224),
            "23097d223405d8228642a477bda255b32aadbce4bda0b3f7e36c9da7"
        );
        assert_eq!(
            hex_of(&r, Algorithm::Sha256),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(
            hex_of(&r, Algorithm::Sha384),
            "cb00753f45a35e8bb5a03d699ac65007272c32ab0eded1631a8b605a43ff5bed\
             8086072ba1e7cc2358baeca134c825a7"
        );
        assert_eq!(
            hex_of(&r, Algorithm::Sha512),
            "ddaf35a193617abacc417349ae20413112e6fa4e89a97ea20a9eeee64b55d39a\
             2192992a274fc1a836ba3c23a3feebbd454d4423643ce80e2a9ac94fa54ca49f"
        );
        assert_eq!(
            hex_of(&r, Algorithm::Sha3_224),
            "e642824c3f8cf24ad09234ee7d3c766fc9a3a5168d0c94ad73b46fdf"
        );
        assert_eq!(
            hex_of(&r, Algorithm::Sha3_256),
            "3a985da74fe225b2045c172d6bd390bd855f086e3e9d525b46bfe24511431532"
        );
        assert_eq!(
            hex_of(&r, Algorithm::Sha3_384),
            "ec01498288516fc926459f58e2c6ad8df9b473cb0fc08c2596da7cf0e49be4b2\
             98d88cea927ac7f539f1edf228376d25"
        );
        assert_eq!(
            hex_of(&r, Algorithm::Sha3_512),
            "b751850b1a57168a5693cd924b6b096e08f621827444f70d884f5d0240d2712e\
             10e116e9192af3c91a7ec57647e3934057340b4cf408d5a56592f8274eec53f0"
        );
        for (a, d) in &r.digests {
            assert_eq!(d.len(), a.digest_len(), "{}", a.name());
        }
    }

    #[test]
    fn formats() {
        let r = hash_text("abc", LineBreaks::Lf, None);
        assert_eq!(
            format(r.get(Algorithm::Sha256), Format::Base64),
            "ungWv48Bz+pBQUDeXa4iI7ADYaOWF3qctBD/YfIAFa0="
        );
        assert_eq!(
            format(r.get(Algorithm::Md5), Format::HexUpper),
            "900150983CD24FB0D6963F7D28E17F72"
        );
    }

    #[test]
    fn line_breaks() {
        let lf = hash_text("a\nb", LineBreaks::Lf, None);
        assert_eq!(
            hex_of(&lf, Algorithm::Sha256),
            "7e18f737311b2dc3b2f269dd78396b0351f14fb66efa879f768cb23181883c78"
        );
        let crlf = hash_text("a\nb", LineBreaks::CrLf, None);
        assert_eq!(
            hex_of(&crlf, Algorithm::Sha256),
            "18745f36a05e29072709042d6062ce54f1b08ff36c27ba80c39f81fb010c8ce2"
        );
        assert_eq!(
            hash_text("a\r\nb", LineBreaks::Lf, None),
            lf,
            "CRLF input written as LF"
        );
        assert_eq!(hash_text("a\rb", LineBreaks::CrLf, None), crlf);
    }

    #[test]
    fn hmac_rfc_4231_test_case_2() {
        let key = key_bytes("Jefe", KeyFormat::Text).unwrap();
        let r = hash_text("what do ya want for nothing?", LineBreaks::Lf, Some(&key));
        assert!(r.keyed);
        assert_eq!(
            hex_of(&r, Algorithm::Sha224),
            "a30e01098bc6dbbf45690f3a7e9e6d0f8bbea2a39e6148008fd05e44"
        );
        assert_eq!(
            hex_of(&r, Algorithm::Sha256),
            "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843"
        );
        assert_eq!(
            hex_of(&r, Algorithm::Sha512),
            "164b7a7bfcf819e2e395fbe73b56e0a387bd64222e831fd610270cd7ea250554\
             9758bf75c05a994a6d034f65f8f0e6fdcaeab1a34d4a6b4b636e070a38bce737"
        );
        // RFC 2202 for MD5 and SHA-1.
        assert_eq!(
            hex_of(&r, Algorithm::Md5),
            "750c783e6ab0b503eaa86e310a5db738"
        );
        assert_eq!(
            hex_of(&r, Algorithm::Sha1),
            "effcdf6ae5eb2fa2d27416d5f184df9c259a7c79"
        );
    }

    #[test]
    fn hmac_key_formats() {
        assert_eq!(key_bytes("4a656665", KeyFormat::Hex).unwrap(), b"Jefe");
        assert_eq!(key_bytes("4a 65 66 65", KeyFormat::Hex).unwrap(), b"Jefe");
        assert_eq!(key_bytes("SmVmZQ==", KeyFormat::Base64).unwrap(), b"Jefe");
        assert_eq!(key_bytes("xyz", KeyFormat::Hex), Err(KeyError::NotHex));
        assert!(KeyError::NotHex.to_string().contains("not valid hex"));
        assert_eq!(key_bytes("@@", KeyFormat::Base64), Err(KeyError::NotBase64));
    }

    #[test]
    fn compare_matches() {
        let r = hash_text("abc", LineBreaks::Lf, None);
        let colons = "BA:78:16:BF:8F:01:CF:EA:41:41:40:DE:5D:AE:22:23:B0:03:61:A3:96:17:7A:9C:B4:10:FF:61:F2:00:15:AD";
        let c = compare(colons, &r);
        assert_eq!(c, Comparison::Matches(Algorithm::Sha256));
        assert_eq!(c.to_string(), "Matches SHA-256.");
        assert_eq!(
            compare("ungWv48Bz+pBQUDeXa4iI7ADYaOWF3qctBD/YfIAFa0=", &r),
            Comparison::Matches(Algorithm::Sha256)
        );
        assert_eq!(
            compare(" 9001 5098 3cd2 4fb0 d696 3f7d 28e1 7f72 ", &r),
            Comparison::Matches(Algorithm::Md5)
        );
    }

    #[test]
    fn compare_no_match_and_not_a_hash() {
        let r = hash_text("abc", LineBreaks::Lf, None);
        let c = compare(&"0".repeat(64), &r);
        assert_eq!(
            c,
            Comparison::NoMatch(vec![Algorithm::Sha256, Algorithm::Sha3_256])
        );
        assert_eq!(c.to_string(), "Matches neither SHA-256 nor SHA3-256.");
        assert_eq!(
            compare(&"0".repeat(40), &r).to_string(),
            "Does not match SHA-1."
        );
        assert_eq!(compare("hello there", &r), Comparison::NotAHash);
        assert_eq!(compare("  ", &r), Comparison::Empty);
    }

    #[test]
    fn reader_matches_text_and_can_be_cancelled() {
        let progress = AtomicU64::new(0);
        let cancel = AtomicBool::new(false);
        let r = hash_reader(&b"abc"[..], None, &progress, &cancel)
            .unwrap()
            .unwrap();
        assert_eq!(r, hash_text("abc", LineBreaks::Lf, None));
        assert_eq!(progress.load(Ordering::Relaxed), 3);

        cancel.store(true, Ordering::Relaxed);
        assert_eq!(
            hash_reader(&b"abc"[..], None, &progress, &cancel).unwrap(),
            None
        );
    }

    /// 200 MB generated as it is read, so it never exists in memory; each read asks for at
    /// most one buffer, and the result equals SHA-256 fed the same bytes directly.
    #[test]
    #[ignore = "slow: hashes 200 MB ten ways; run with --ignored"]
    fn a_200_mb_stream_is_hashed_a_buffer_at_a_time() {
        struct Generated {
            left: u64,
            largest_read: usize,
        }
        impl Read for Generated {
            fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
                self.largest_read = self.largest_read.max(buf.len());
                let n = (buf.len() as u64).min(self.left) as usize;
                for (i, b) in buf[..n].iter_mut().enumerate() {
                    *b = (i % 251) as u8;
                }
                self.left -= n as u64;
                Ok(n)
            }
        }
        const SIZE: u64 = 200 << 20;
        let mut source = Generated {
            left: SIZE,
            largest_read: 0,
        };
        let progress = AtomicU64::new(0);
        let cancel = AtomicBool::new(false);
        let r = hash_reader(&mut source, None, &progress, &cancel)
            .unwrap()
            .unwrap();
        assert_eq!(progress.load(Ordering::Relaxed), SIZE);
        assert_eq!(source.largest_read, BUFFER, "one buffer at a time");

        let chunk: Vec<u8> = (0..BUFFER).map(|i| (i % 251) as u8).collect();
        let mut sha = sha2::Sha256::new();
        for _ in 0..SIZE / BUFFER as u64 {
            Digest::update(&mut sha, &chunk);
        }
        assert_eq!(r.get(Algorithm::Sha256), sha.finalize().as_slice());
    }

    #[test]
    fn hashes_look_like_hashes() {
        assert!(looks_like_hash("900150983cd24fb0d6963f7d28e17f72"));
        assert!(!looks_like_hash("900150983cd24fb0d6963f7d28e17f7"));
        assert!(!looks_like_hash("zz0150983cd24fb0d6963f7d28e17f72"));
    }
}
