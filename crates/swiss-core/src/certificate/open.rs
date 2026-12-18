//! Reading certificates from PEM text, DER files and PKCS#12 files, deciding the format from the
//! content.

use std::fmt;

use der::asn1::{AnyRef, ObjectIdentifier};
use der::{Decode, SliceReader, Tag};
use zeroize::Zeroize;

use crate::pem;

/// Files larger than this are refused: certificate files are a few kilobytes.
pub const MAX_BYTES: usize = 10 * 1024 * 1024;

/// What the source turned out to be.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Pem,
    Der,
    Pkcs12,
}

/// Certificates read from one file or paste.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Opened {
    pub format: Format,
    /// DER of each distinct certificate, in source order.
    pub certificates: Vec<Vec<u8>>,
    /// The source held a private key. The key itself was dropped.
    pub has_private_key: bool,
}

/// Why a source did not open.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OpenError {
    TooLarge,
    NotACertificate,
    /// A PKCS#12 file that the empty password does not open.
    NeedsPassword,
    /// A PKCS#12 file that the given password does not open.
    WrongPassword,
    /// A PKCS#12 file protected in a way the viewer cannot open.
    Unsupported,
    /// A `CERTIFICATE` block or DER file that could not be read; the number counts from 1.
    Damaged {
        certificate: usize,
    },
}

impl fmt::Display for OpenError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            OpenError::TooLarge => f.write_str(
                "This file is over 10 MB, which is too large for a certificate file. Nothing was opened.",
            ),
            OpenError::NotACertificate => f.write_str(
                "This isn't a certificate the viewer can read. Open a PEM, DER, CRT, CER, PFX or P12 file.",
            ),
            OpenError::NeedsPassword => f.write_str("This file needs a password."),
            OpenError::WrongPassword => f.write_str("That password didn't open the file."),
            OpenError::Unsupported => f.write_str(
                "This file is protected with an encryption method the viewer can't open.",
            ),
            OpenError::Damaged { certificate } => {
                write!(f, "Certificate {certificate} in this file is damaged and can't be read.")
            }
        }
    }
}

/// Opens `bytes`, deciding the format from the content rather than a file name. For PKCS#12,
/// `None` tries the empty password and answers [`OpenError::NeedsPassword`] when that fails;
/// `Some` tries that password and answers [`OpenError::WrongPassword`].
pub fn open(bytes: &[u8], password: Option<&str>) -> Result<Opened, OpenError> {
    if bytes.len() > MAX_BYTES {
        return Err(OpenError::TooLarge);
    }
    if contains(bytes, b"-----BEGIN ") {
        return open_pem(&String::from_utf8_lossy(bytes));
    }
    if let Ok((rest, _)) = x509_parser::parse_x509_certificate(bytes)
        && rest.is_empty()
    {
        return Ok(Opened {
            format: Format::Der,
            certificates: vec![bytes.to_vec()],
            has_private_key: false,
        });
    }
    if looks_like_pfx(bytes) {
        return open_pkcs12(bytes, password);
    }
    Err(OpenError::NotACertificate)
}

/// Whether `text` holds at least one `CERTIFICATE` block, for Paste PEM.
pub fn has_pem_certificate(text: &str) -> bool {
    pem::blocks(text)
        .iter()
        .any(|b| is_certificate_label(&b.label))
}

pub(super) fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack.windows(needle.len()).any(|w| w == needle)
}

fn is_certificate_label(label: &str) -> bool {
    matches!(
        label,
        "CERTIFICATE" | "X509 CERTIFICATE" | "TRUSTED CERTIFICATE"
    )
}

fn open_pem(text: &str) -> Result<Opened, OpenError> {
    let mut certificates = Vec::new();
    let mut has_private_key = false;
    let mut number = 0;
    for mut block in pem::blocks(text) {
        if block.is_private_key() {
            has_private_key = true;
            if let Ok(der) = block.der.as_mut() {
                der.zeroize();
            }
            continue;
        }
        if !is_certificate_label(&block.label) {
            continue;
        }
        number += 1;
        let der = block.der.map_err(|_| OpenError::Damaged {
            certificate: number,
        })?;
        // A TRUSTED CERTIFICATE carries OpenSSL's trust settings after the certificate.
        let len = match x509_parser::parse_x509_certificate(&der) {
            Ok((rest, _)) => der.len() - rest.len(),
            Err(_) => {
                return Err(OpenError::Damaged {
                    certificate: number,
                });
            }
        };
        push_distinct(&mut certificates, der[..len].to_vec());
    }
    if certificates.is_empty() {
        return Err(OpenError::NotACertificate);
    }
    Ok(Opened {
        format: Format::Pem,
        certificates,
        has_private_key,
    })
}

fn push_distinct(list: &mut Vec<Vec<u8>>, der: Vec<u8>) {
    if !list.contains(&der) {
        list.push(der);
    }
}

const ID_DATA: ObjectIdentifier = ObjectIdentifier::new_unwrap("1.2.840.113549.1.7.1");
const ID_SIGNED_DATA: ObjectIdentifier = ObjectIdentifier::new_unwrap("1.2.840.113549.1.7.2");

/// A PFX: `SEQUENCE { INTEGER 3, ContentInfo { data or signedData, … }, … }`.
fn looks_like_pfx(bytes: &[u8]) -> bool {
    let Ok(outer) = AnyRef::from_der(bytes) else {
        return false;
    };
    if der::Tagged::tag(&outer) != Tag::Sequence {
        return false;
    }
    let read = || -> der::Result<bool> {
        let mut r = SliceReader::new(outer.value())?;
        let version = u8::decode(&mut r)?;
        let content = AnyRef::decode(&mut r)?;
        if version != 3 || der::Tagged::tag(&content) != Tag::Sequence {
            return Ok(false);
        }
        let mut c = SliceReader::new(content.value())?;
        let kind = ObjectIdentifier::decode(&mut c)?;
        Ok(kind == ID_DATA || kind == ID_SIGNED_DATA)
    };
    read().unwrap_or(false)
}

fn open_pkcs12(bytes: &[u8], password: Option<&str>) -> Result<Opened, OpenError> {
    use p12_keystore::error::Error;
    match p12_keystore::Pkcs12Archive::from_pkcs12(bytes, password.unwrap_or("")) {
        Ok(archive) => {
            let has_private_key = !archive.keys.is_empty();
            // p12-keystore keeps decrypted keys in a plain Vec it does not wipe; drop them here.
            drop(archive.keys);
            let mut certificates = Vec::new();
            for bag in archive.certs {
                push_distinct(&mut certificates, bag.cert.as_der().to_vec());
            }
            if certificates.is_empty() {
                return Err(OpenError::NotACertificate);
            }
            Ok(Opened {
                format: Format::Pkcs12,
                certificates,
                has_private_key,
            })
        }
        Err(Error::UnsupportedEncryptionScheme | Error::UnsupportedMacAlgorithm) => {
            Err(OpenError::Unsupported)
        }
        Err(_) if password.is_none() => Err(OpenError::NeedsPassword),
        Err(_) => Err(OpenError::WrongPassword),
    }
}
