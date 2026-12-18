//! Finds PEM blocks (`-----BEGIN LABEL-----` … `-----END LABEL-----`) in text, with any text
//! around and between them, CRLF or LF line endings, and whitespace inside the Base64.

use crate::base64::{self, Alphabet};

/// One block, in the order it appears.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Block {
    /// The label between `BEGIN ` and the dashes, such as `CERTIFICATE` or `PRIVATE KEY`.
    pub label: String,
    /// The decoded contents, or why they could not be decoded.
    pub der: Result<Vec<u8>, Damaged>,
}

/// Why a block's contents could not be read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Damaged {
    /// No matching `-----END …-----` line.
    NoEnd,
    /// The Base64 between the lines is not valid.
    BadBase64,
}

impl Block {
    /// A label that means the block holds a private key (`PRIVATE KEY`, `RSA PRIVATE KEY`,
    /// `EC PRIVATE KEY`, `ENCRYPTED PRIVATE KEY`, `OPENSSH PRIVATE KEY`).
    pub fn is_private_key(&self) -> bool {
        self.label.ends_with("PRIVATE KEY")
    }
}

/// Whether `text` holds at least one `-----BEGIN` line.
pub fn looks_like_pem(text: &str) -> bool {
    text.contains("-----BEGIN ")
}

/// Every block in `text`.
pub fn blocks(text: &str) -> Vec<Block> {
    const BEGIN: &str = "-----BEGIN ";
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(at) = rest.find(BEGIN) {
        let after = &rest[at + BEGIN.len()..];
        let Some(label_end) = after.find("-----") else {
            break;
        };
        let label = after[..label_end].trim().to_owned();
        let body_start = &after[label_end + 5..];
        let end_line = format!("-----END {label}-----");
        match body_start.find(&end_line) {
            Some(end) => {
                let der = decode_body(&body_start[..end]);
                out.push(Block { label, der });
                rest = &body_start[end + end_line.len()..];
            }
            None => {
                out.push(Block {
                    label,
                    der: Err(Damaged::NoEnd),
                });
                // Look for later blocks after this BEGIN line.
                rest = body_start;
            }
        }
    }
    out
}

/// The Base64 body, skipping RFC 1421 header lines such as `Proc-Type: 4,ENCRYPTED`.
fn decode_body(body: &str) -> Result<Vec<u8>, Damaged> {
    let base64: String = body
        .lines()
        .filter(|line| !line.contains(':'))
        .collect::<Vec<_>>()
        .join("\n");
    match base64::decode(&base64, Alphabet::Standard) {
        Ok(bytes) if !bytes.is_empty() => Ok(bytes),
        _ => Err(Damaged::BadBase64),
    }
}

/// Wraps `der` as a PEM block with 64-character lines and LF line endings.
pub fn encode(label: &str, der: &[u8]) -> String {
    let b64 = base64::encode(der, Alphabet::Standard);
    let mut out = format!("-----BEGIN {label}-----\n");
    for chunk in b64.as_bytes().chunks(64) {
        out.push_str(std::str::from_utf8(chunk).unwrap_or_default());
        out.push('\n');
    }
    out.push_str(&format!("-----END {label}-----\n"));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(path: &str) -> String {
        std::fs::read_to_string(format!(
            "{}/tests/fixtures/{path}",
            env!("CARGO_MANIFEST_DIR")
        ))
        .unwrap()
    }

    #[test]
    fn chain_with_text_around_blocks() {
        let blocks = blocks(&fixture("certs/chain-test.pem"));
        assert_eq!(blocks.len(), 3);
        assert!(
            blocks
                .iter()
                .all(|b| b.label == "CERTIFICATE" && b.der.is_ok())
        );
    }

    #[test]
    fn crlf_line_endings() {
        let text = fixture("certs/leaf-test.cert.pem").replace('\n', "\r\n");
        let blocks = blocks(&text);
        assert_eq!(blocks.len(), 1);
        let der = std::fs::read(format!(
            "{}/tests/fixtures/certs/leaf-test.cert.der",
            env!("CARGO_MANIFEST_DIR")
        ))
        .unwrap();
        assert_eq!(blocks[0].der.as_ref().unwrap(), &der);
    }

    #[test]
    fn mixed_labels_and_private_keys() {
        let blocks = blocks(&fixture("certs/leaf-with-key-test.pem"));
        let labels: Vec<_> = blocks.iter().map(|b| b.label.as_str()).collect();
        assert_eq!(labels, ["CERTIFICATE", "PRIVATE KEY"]);
        assert!(!blocks[0].is_private_key());
        assert!(blocks[1].is_private_key());
    }

    #[test]
    fn damaged_blocks() {
        let no_end = blocks("-----BEGIN CERTIFICATE-----\nMIIB\n");
        assert_eq!(no_end[0].der, Err(Damaged::NoEnd));
        let bad = blocks("-----BEGIN CERTIFICATE-----\n$$$$\n-----END CERTIFICATE-----\n");
        assert_eq!(bad[0].der, Err(Damaged::BadBase64));
        assert!(blocks("no pem here").is_empty());
    }

    #[test]
    fn encode_round_trips() {
        let der: Vec<u8> = (0..=200).collect();
        let pem = encode("TEST", &der);
        assert!(pem.lines().all(|l| l.len() <= 64));
        assert_eq!(blocks(&pem)[0].der.as_ref().unwrap(), &der);
    }
}
