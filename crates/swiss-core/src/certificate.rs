//! Opens X.509 certificates from PEM text, DER files and PKCS#12 (`.pfx` / `.p12`) files, puts
//! them in chain order and describes each one as text for the certificate viewer.
//!
//! Private keys are only noticed: `open` sets [`Opened::has_private_key`] and drops the key. The
//! viewer never checks trust, revocation or signatures, and nothing here touches the network.

use std::fmt;
use std::net::{Ipv4Addr, Ipv6Addr};

use der::asn1::{AnyRef, ObjectIdentifier};
use der::{Decode, SliceReader, Tag};
use sha1::Sha1;
use sha2::{Digest, Sha256};
use x509_parser::certificate::X509Certificate;
use x509_parser::extensions::{DistributionPointName, GeneralName, ParsedExtension};
use x509_parser::x509::X509Name;
use zeroize::Zeroize;

use crate::pem;
use crate::pubkey::PublicKey;
use crate::when;

#[cfg(test)]
mod tests;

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

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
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

// Chain.

/// One certificate's place in the chain list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Link {
    /// Index into [`Opened::certificates`].
    pub index: usize,
    pub self_signed: bool,
    /// Part of the chain, rather than a leftover listed after it.
    pub in_chain: bool,
}

/// The certificates from root to end certificate, then any that do not fit, in source order.
pub fn chain(certificates: &[Vec<u8>]) -> Vec<Link> {
    let names: Vec<Option<(Vec<u8>, Vec<u8>)>> = certificates
        .iter()
        .map(|der| {
            x509_parser::parse_x509_certificate(der)
                .ok()
                .map(|(_, c)| (c.subject().as_raw().to_vec(), c.issuer().as_raw().to_vec()))
        })
        .collect();
    let self_signed = |i: usize| names[i].as_ref().is_some_and(|(s, iss)| s == iss);
    let issues = |a: usize, b: usize| {
        a != b && matches!((&names[a], &names[b]), (Some((sa, _)), Some((_, ib))) if sa == ib)
    };
    let n = certificates.len();
    // The end certificate issues no other; the first in source order when there are several.
    let end = (0..n)
        .find(|&i| names[i].is_some() && !(0..n).any(|j| issues(i, j)))
        .unwrap_or(0);
    let mut path = vec![end];
    let mut current = end;
    while !self_signed(current) {
        match (0..n).find(|&j| !path.contains(&j) && issues(j, current)) {
            Some(next) => {
                path.push(next);
                current = next;
            }
            None => break,
        }
    }
    path.reverse();
    let mut out: Vec<Link> = path
        .iter()
        .map(|&i| Link {
            index: i,
            self_signed: self_signed(i),
            in_chain: true,
        })
        .collect();
    out.extend((0..n).filter(|i| !path.contains(i)).map(|i| Link {
        index: i,
        self_signed: self_signed(i),
        in_chain: false,
    }));
    out
}

/// The position in a [`chain`] list of the end certificate, selected when a source opens.
pub fn end_position(links: &[Link]) -> usize {
    links.iter().rposition(|l| l.in_chain).unwrap_or(0)
}

// Details.

/// What the dates say about a certificate on a given day.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Valid { until: i64 },
    Expired { at: i64 },
    NotYetValid { from: i64 },
}

impl Status {
    pub fn at(not_before: i64, not_after: i64, now: i64) -> Status {
        if now < not_before {
            Status::NotYetValid { from: not_before }
        } else if now > not_after {
            Status::Expired { at: not_after }
        } else {
            Status::Valid { until: not_after }
        }
    }

    /// The title and sentence: `("Valid", "Expires in 41 days, on 28 Jan 2027.")`.
    pub fn line(&self, now: i64) -> (&'static str, String) {
        match *self {
            Status::Valid { until } => (
                "Valid",
                format!(
                    "Expires in {}, on {}.",
                    when::duration(until - now),
                    when::date(until)
                ),
            ),
            Status::Expired { at } => (
                "Expired",
                format!(
                    "Expired {} ago, on {}.",
                    when::duration(now - at),
                    when::date(at)
                ),
            ),
            Status::NotYetValid { from } => (
                "Not valid yet",
                format!(
                    "Becomes valid in {}, on {}.",
                    when::duration(from - now),
                    when::date(from)
                ),
            ),
        }
    }

    pub fn is_bad(&self) -> bool {
        !matches!(self, Status::Valid { .. })
    }
}

/// One alternative name, such as `("DNS", "api.example.com")`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AltName {
    pub kind: &'static str,
    pub value: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Extension {
    /// "Key usage", or the numeric identifier when the viewer does not know it.
    pub name: String,
    pub oid: String,
    pub critical: bool,
    pub value: String,
}

/// Everything the details panel shows, as text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Details {
    /// The common name, or the whole subject when there is none, for the chain list.
    pub short_name: String,
    pub subject: String,
    pub issuer: String,
    pub self_signed: bool,
    pub not_before: i64,
    pub not_after: i64,
    /// "30 Oct 2026, 00:00 UTC to 28 Jan 2027, 23:59 UTC".
    pub validity: String,
    pub alt_names: Vec<AltName>,
    /// "RSA 2048-bit · signed with SHA-256 and RSA".
    pub key: String,
    pub serial: String,
    pub sha256: String,
    pub sha1: String,
    pub extensions: Vec<Extension>,
    /// "Server authentication · not a CA · 4 more".
    pub extension_summary: String,
}

impl Details {
    pub fn status(&self, now: i64) -> Status {
        Status::at(self.not_before, self.not_after, now)
    }
}

/// Describes one certificate. `None` when `der` is not a certificate.
pub fn details(der: &[u8]) -> Option<Details> {
    let (_, cert) = x509_parser::parse_x509_certificate(der).ok()?;
    let not_before = cert.validity().not_before.timestamp();
    let not_after = cert.validity().not_after.timestamp();
    let extensions: Vec<Extension> = cert.extensions().iter().map(extension).collect();
    Some(Details {
        short_name: short_name(cert.subject()),
        subject: distinguished_name(cert.subject()),
        issuer: distinguished_name(cert.issuer()),
        self_signed: cert.subject().as_raw() == cert.issuer().as_raw(),
        not_before,
        not_after,
        validity: format!(
            "{} to {}",
            when::minute(not_before),
            when::minute(not_after)
        ),
        alt_names: alt_names(&cert),
        key: key_line(&cert),
        serial: serial(cert.raw_serial()),
        sha256: colon_hex(&Sha256::digest(der)),
        sha1: colon_hex(&Sha1::digest(der)),
        extension_summary: extension_summary(&cert),
        extensions,
    })
}

/// Upper-case hexadecimal bytes separated by colons: `2A:BA:9E`.
pub fn colon_hex(bytes: &[u8]) -> String {
    bytes
        .iter()
        .map(|b| format!("{b:02X}"))
        .collect::<Vec<_>>()
        .join(":")
}

fn serial(raw: &[u8]) -> String {
    // DER adds a zero byte to keep a large serial positive; it is not part of the number.
    let trimmed = match raw {
        [0, rest @ ..] if !rest.is_empty() => rest,
        _ => raw,
    };
    colon_hex(trimmed)
}

fn attribute_name(oid: &str) -> Option<&'static str> {
    Some(match oid {
        "2.5.4.3" => "CN",
        "2.5.4.6" => "C",
        "2.5.4.7" => "L",
        "2.5.4.8" => "ST",
        "2.5.4.9" => "STREET",
        "2.5.4.10" => "O",
        "2.5.4.11" => "OU",
        "2.5.4.5" => "serialNumber",
        "2.5.4.4" => "SN",
        "2.5.4.42" => "GN",
        "2.5.4.12" => "title",
        "2.5.4.17" => "postalCode",
        "2.5.4.97" => "organizationIdentifier",
        "1.2.840.113549.1.9.1" => "emailAddress",
        "0.9.2342.19200300.100.1.25" => "DC",
        "0.9.2342.19200300.100.1.1" => "UID",
        _ => return None,
    })
}

fn escape_dn_value(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for (i, ch) in value.chars().enumerate() {
        let edge =
            (i == 0 && (ch == ' ' || ch == '#')) || (i + 1 == value.chars().count() && ch == ' ');
        if edge || matches!(ch, ',' | '+' | '"' | '\\' | '<' | '>' | ';') {
            out.push('\\');
        }
        out.push(ch);
    }
    out
}

/// RFC 4514 order: the most specific part first, `CN=api.example.com, O=Example Ltd, C=GB`.
pub fn distinguished_name(name: &X509Name<'_>) -> String {
    let rdns: Vec<String> = name
        .iter_rdn()
        .map(|rdn| {
            rdn.iter()
                .map(|attr| {
                    let oid = attr.attr_type().to_id_string();
                    let key = attribute_name(&oid).map_or(oid.clone(), str::to_owned);
                    let value = match attr.as_str() {
                        Ok(s) => escape_dn_value(s),
                        Err(_) => format!("#{}", plain_hex(attr.attr_value().data)),
                    };
                    format!("{key}={value}")
                })
                .collect::<Vec<_>>()
                .join("+")
        })
        .collect();
    let joined: Vec<String> = rdns.into_iter().rev().collect();
    if joined.is_empty() {
        "(empty)".to_owned()
    } else {
        joined.join(", ")
    }
}

fn short_name(name: &X509Name<'_>) -> String {
    name.iter_common_name()
        .next()
        .and_then(|cn| cn.as_str().ok())
        .map(str::to_owned)
        .unwrap_or_else(|| distinguished_name(name))
}

fn plain_hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn general_name(name: &GeneralName<'_>) -> Option<AltName> {
    let (kind, value) = match name {
        GeneralName::DNSName(s) => ("DNS", (*s).to_owned()),
        GeneralName::RFC822Name(s) => ("Email", (*s).to_owned()),
        GeneralName::URI(s) => ("URI", (*s).to_owned()),
        GeneralName::IPAddress(bytes) => ("IP", ip(bytes)?),
        GeneralName::DirectoryName(n) => ("Directory name", distinguished_name(n)),
        _ => return None,
    };
    Some(AltName { kind, value })
}

fn ip(bytes: &[u8]) -> Option<String> {
    match bytes.len() {
        4 => Some(Ipv4Addr::from(<[u8; 4]>::try_from(bytes).ok()?).to_string()),
        16 => Some(Ipv6Addr::from(<[u8; 16]>::try_from(bytes).ok()?).to_string()),
        _ => Some(colon_hex(bytes)),
    }
}

fn alt_names(cert: &X509Certificate<'_>) -> Vec<AltName> {
    let Ok(Some(san)) = cert.subject_alternative_name() else {
        return Vec::new();
    };
    san.value
        .general_names
        .iter()
        .filter(|n| !matches!(n, GeneralName::DirectoryName(_)))
        .filter_map(general_name)
        .collect()
}

fn signature_name(oid: &str) -> String {
    match oid {
        "1.2.840.113549.1.1.4" => "MD5 and RSA",
        "1.2.840.113549.1.1.5" => "SHA-1 and RSA",
        "1.2.840.113549.1.1.11" => "SHA-256 and RSA",
        "1.2.840.113549.1.1.12" => "SHA-384 and RSA",
        "1.2.840.113549.1.1.13" => "SHA-512 and RSA",
        "1.2.840.113549.1.1.10" => "RSA-PSS",
        "1.2.840.10045.4.1" => "ECDSA and SHA-1",
        "1.2.840.10045.4.3.2" => "ECDSA and SHA-256",
        "1.2.840.10045.4.3.3" => "ECDSA and SHA-384",
        "1.2.840.10045.4.3.4" => "ECDSA and SHA-512",
        "1.3.101.112" => "Ed25519",
        "1.3.101.113" => "Ed448",
        other => return other.to_owned(),
    }
    .to_owned()
}

fn key_line(cert: &X509Certificate<'_>) -> String {
    let key = PublicKey::from_spki_der(cert.public_key().raw)
        .map(|k| k.describe())
        .unwrap_or_else(|_| "Unknown key".to_owned());
    let signed = signature_name(&cert.signature_algorithm.algorithm.to_id_string());
    format!("{key} · signed with {signed}")
}

fn extension_name(oid: &str) -> Option<&'static str> {
    Some(match oid {
        "2.5.29.14" => "Subject key identifier",
        "2.5.29.15" => "Key usage",
        "2.5.29.17" => "Subject alternative name",
        "2.5.29.18" => "Issuer alternative name",
        "2.5.29.19" => "Basic constraints",
        "2.5.29.30" => "Name constraints",
        "2.5.29.31" => "CRL distribution points",
        "2.5.29.32" => "Certificate policies",
        "2.5.29.33" => "Policy mappings",
        "2.5.29.35" => "Authority key identifier",
        "2.5.29.36" => "Policy constraints",
        "2.5.29.37" => "Extended key usage",
        "2.5.29.54" => "Inhibit any policy",
        "1.3.6.1.5.5.7.1.1" => "Authority information access",
        "1.3.6.1.5.5.7.1.11" => "Subject information access",
        "1.3.6.1.5.5.7.1.24" => "TLS feature",
        "1.3.6.1.4.1.11129.2.4.2" => "Signed certificate timestamps",
        "2.16.840.1.113730.1.1" => "Netscape certificate type",
        "2.16.840.1.113730.1.13" => "Netscape comment",
        _ => return None,
    })
}

fn usage_names(eku: &x509_parser::extensions::ExtendedKeyUsage<'_>) -> Vec<String> {
    let mut names = Vec::new();
    let known = [
        (eku.server_auth, "Server authentication"),
        (eku.client_auth, "Client authentication"),
        (eku.code_signing, "Code signing"),
        (eku.email_protection, "Email protection"),
        (eku.time_stamping, "Time stamping"),
        (eku.ocsp_signing, "OCSP signing"),
        (eku.any, "Any purpose"),
    ];
    names.extend(
        known
            .iter()
            .filter(|(on, _)| *on)
            .map(|(_, n)| (*n).to_owned()),
    );
    names.extend(eku.other.iter().map(|o| o.to_id_string()));
    names
}

fn names_list(names: &[GeneralName<'_>]) -> String {
    names
        .iter()
        .filter_map(general_name)
        .map(|n| format!("{}: {}", n.kind, n.value))
        .collect::<Vec<_>>()
        .join(", ")
}

fn extension(ext: &x509_parser::extensions::X509Extension<'_>) -> Extension {
    let oid = ext.oid.to_id_string();
    let name = extension_name(&oid).map_or_else(|| oid.clone(), str::to_owned);
    let value = match ext.parsed_extension() {
        ParsedExtension::KeyUsage(ku) => {
            let flags = [
                (ku.digital_signature(), "Digital signature"),
                (ku.non_repudiation(), "Non-repudiation"),
                (ku.key_encipherment(), "Key encipherment"),
                (ku.data_encipherment(), "Data encipherment"),
                (ku.key_agreement(), "Key agreement"),
                (ku.key_cert_sign(), "Certificate signing"),
                (ku.crl_sign(), "CRL signing"),
                (ku.encipher_only(), "Encipher only"),
                (ku.decipher_only(), "Decipher only"),
            ];
            flags
                .iter()
                .filter(|(on, _)| *on)
                .map(|(_, n)| *n)
                .collect::<Vec<_>>()
                .join(", ")
        }
        ParsedExtension::ExtendedKeyUsage(eku) => usage_names(eku).join(", "),
        ParsedExtension::BasicConstraints(bc) => match (bc.ca, bc.path_len_constraint) {
            (true, Some(n)) => format!("A CA, path length {n}"),
            (true, None) => "A CA".to_owned(),
            (false, _) => "Not a CA".to_owned(),
        },
        ParsedExtension::SubjectKeyIdentifier(id) => colon_hex(id.0),
        ParsedExtension::AuthorityKeyIdentifier(aki) => match &aki.key_identifier {
            Some(id) => colon_hex(id.0),
            None => colon_hex(ext.value),
        },
        ParsedExtension::SubjectAlternativeName(san) => names_list(&san.general_names),
        ParsedExtension::IssuerAlternativeName(ian) => names_list(&ian.general_names),
        ParsedExtension::CRLDistributionPoints(points) => points
            .iter()
            .filter_map(|p| match &p.distribution_point {
                Some(DistributionPointName::FullName(names)) => Some(names_list(names)),
                _ => None,
            })
            .collect::<Vec<_>>()
            .join(", "),
        ParsedExtension::AuthorityInfoAccess(aia) => aia
            .accessdescs
            .iter()
            .filter_map(|d| {
                let method = match d.access_method.to_id_string().as_str() {
                    "1.3.6.1.5.5.7.48.1" => "OCSP".to_owned(),
                    "1.3.6.1.5.5.7.48.2" => "CA issuers".to_owned(),
                    other => other.to_owned(),
                };
                general_name(&d.access_location).map(|n| format!("{method}: {}", n.value))
            })
            .collect::<Vec<_>>()
            .join(", "),
        ParsedExtension::CertificatePolicies(policies) => policies
            .iter()
            .map(|p| p.policy_id.to_id_string())
            .collect::<Vec<_>>()
            .join(", "),
        _ => colon_hex(ext.value),
    };
    Extension {
        name,
        oid,
        critical: ext.critical,
        value,
    }
}

fn extension_summary(cert: &X509Certificate<'_>) -> String {
    let total = cert.extensions().len();
    if total == 0 {
        return "None".to_owned();
    }
    let mut parts = Vec::new();
    if let Ok(Some(eku)) = cert.extended_key_usage()
        && let Some(first) = usage_names(eku.value).into_iter().next()
    {
        parts.push(first);
    }
    if let Ok(Some(bc)) = cert.basic_constraints() {
        parts.push(if bc.value.ca { "a CA" } else { "not a CA" }.to_owned());
    }
    let rest = total - parts.len();
    match (parts.is_empty(), rest) {
        (true, 1) => "1 extension".to_owned(),
        (true, n) => format!("{n} extensions"),
        (false, 0) => parts.join(" · "),
        (false, n) => format!("{} · {n} more", parts.join(" · ")),
    }
}
