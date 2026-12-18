use super::details::{escape_dn_value, serial};
use super::open::contains;
use super::*;
use crate::pem;
use crate::when::DESIGN_NOW;

const DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/certs/");

fn fixture(name: &str) -> Vec<u8> {
    std::fs::read(format!("{DIR}{name}")).unwrap_or_else(|e| panic!("{name}: {e}"))
}

fn one(name: &str) -> Details {
    let opened = open(&fixture(name), None).unwrap();
    details(&opened.certificates[0]).unwrap()
}

fn names(opened: &Opened, links: &[Link]) -> Vec<String> {
    links
        .iter()
        .map(|l| details(&opened.certificates[l.index]).unwrap().short_name)
        .collect()
}

// 5.1 Opening.

#[test]
fn every_certificate_fixture_opens() {
    for name in [
        "root-test.cert.pem",
        "issuing-test.cert.pem",
        "leaf-test.cert.pem",
        "ec-p256-test.cert.pem",
        "unknown-extension-test.cert.pem",
    ] {
        let opened = open(&fixture(name), None).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(opened.format, Format::Pem);
        assert_eq!(opened.certificates.len(), 1, "{name}");
        assert!(!opened.has_private_key);
    }
}

#[test]
fn a_pem_chain_with_text_around_it_opens_all_three() {
    let opened = open(&fixture("chain-test.pem"), None).unwrap();
    assert_eq!(opened.certificates.len(), 3);
}

#[test]
fn der_is_found_from_the_content_not_the_name() {
    // The file name never reaches `open`: a DER file called server.pem is still DER.
    let opened = open(&fixture("leaf-test.cert.der"), None).unwrap();
    assert_eq!(opened.format, Format::Der);
    let pem = open(&fixture("leaf-test.cert.pem"), None).unwrap();
    assert_eq!(opened.certificates, pem.certificates);
}

#[test]
fn a_private_key_block_is_noticed_and_not_kept() {
    let opened = open(&fixture("leaf-with-key-test.pem"), None).unwrap();
    assert!(opened.has_private_key);
    assert_eq!(opened.certificates.len(), 1);
    let key = pem::blocks(&String::from_utf8(fixture("leaf-with-key-test.pem")).unwrap())
        .into_iter()
        .find(|b| b.is_private_key())
        .unwrap()
        .der
        .unwrap();
    assert!(!contains(&opened.certificates.concat(), &key[..32]));
}

#[test]
fn pfx_with_a_password_asks_then_opens() {
    for name in ["current-test.pfx", "legacy-test.pfx"] {
        let bytes = fixture(name);
        assert_eq!(open(&bytes, None), Err(OpenError::NeedsPassword), "{name}");
        assert_eq!(
            open(&bytes, Some("wrong")),
            Err(OpenError::WrongPassword),
            "{name}"
        );
        assert_eq!(
            open(&bytes, Some("")),
            Err(OpenError::WrongPassword),
            "{name}"
        );
        let opened = open(&bytes, Some("test-password")).unwrap();
        assert_eq!(opened.format, Format::Pkcs12);
        assert_eq!(opened.certificates.len(), 3, "{name}");
        assert!(opened.has_private_key);
    }
}

#[test]
fn pfx_with_an_empty_password_opens_without_asking() {
    let opened = open(&fixture("empty-password-test.pfx"), None).unwrap();
    assert_eq!(opened.certificates.len(), 3);
    assert!(opened.has_private_key);
}

#[test]
fn other_files_are_not_certificates() {
    let key = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/keys/rsa-2048-test.key.pem"
    ))
    .unwrap();
    for bytes in [
        b"hello".to_vec(),
        Vec::new(),
        key,
        vec![0x30, 0x03, 0x02, 0x01, 0x03],
        b"{\"kty\":\"RSA\"}".to_vec(),
    ] {
        assert_eq!(open(&bytes, None), Err(OpenError::NotACertificate));
    }
    assert_eq!(
        OpenError::NotACertificate.to_string(),
        "This isn't a certificate the viewer can read. Open a PEM, DER, CRT, CER, PFX or P12 file."
    );
}

#[test]
fn a_damaged_block_is_named() {
    let text = "-----BEGIN CERTIFICATE-----\nMIIB\n-----END CERTIFICATE-----\n";
    assert_eq!(
        open(text.as_bytes(), None),
        Err(OpenError::Damaged { certificate: 1 })
    );
}

#[test]
fn files_over_ten_megabytes_are_refused() {
    let mut big = fixture("leaf-test.cert.der");
    big.resize(MAX_BYTES + 1, 0);
    assert_eq!(open(&big, None), Err(OpenError::TooLarge));
}

#[test]
fn paste_needs_a_certificate_block() {
    assert!(has_pem_certificate(
        &String::from_utf8(fixture("chain-test.pem")).unwrap()
    ));
    assert!(!has_pem_certificate(
        "-----BEGIN PUBLIC KEY-----\nAA==\n-----END PUBLIC KEY-----"
    ));
    assert!(!has_pem_certificate("just words"));
}

// 5.2 Chain.

#[test]
fn the_chain_runs_from_root_to_end_whatever_the_source_order() {
    let opened = open(&fixture("chain-test.pem"), None).unwrap();
    let expected = [
        "Example Root CA",
        "Example Issuing CA G2",
        "api.example.com",
    ];
    let orders: [[usize; 3]; 6] = [
        [0, 1, 2],
        [0, 2, 1],
        [1, 0, 2],
        [1, 2, 0],
        [2, 0, 1],
        [2, 1, 0],
    ];
    for order in orders {
        let shuffled = Opened {
            certificates: order
                .iter()
                .map(|&i| opened.certificates[i].clone())
                .collect(),
            ..opened.clone()
        };
        let links = chain(&shuffled.certificates);
        assert_eq!(names(&shuffled, &links), expected, "{order:?}");
        assert!(links.iter().all(|l| l.in_chain));
        assert_eq!(end_position(&links), 2);
        assert_eq!(
            links.iter().map(|l| l.self_signed).collect::<Vec<_>>(),
            [true, false, false]
        );
    }
}

#[test]
fn a_lone_end_certificate_is_its_own_chain() {
    let opened = open(&fixture("leaf-test.cert.pem"), None).unwrap();
    let links = chain(&opened.certificates);
    assert_eq!(links.len(), 1);
    assert!(links[0].in_chain && !links[0].self_signed);
    assert_eq!(end_position(&links), 0);
}

#[test]
fn unrelated_certificates_follow_the_chain_in_source_order() {
    let mut certificates = open(&fixture("ec-p256-test.cert.pem"), None)
        .unwrap()
        .certificates;
    certificates.extend(
        open(&fixture("unknown-extension-test.cert.pem"), None)
            .unwrap()
            .certificates,
    );
    certificates.extend(
        open(&fixture("leaf-test.cert.pem"), None)
            .unwrap()
            .certificates,
    );
    let opened = Opened {
        format: Format::Pem,
        certificates,
        has_private_key: false,
    };
    let links = chain(&opened.certificates);
    assert_eq!(
        names(&opened, &links),
        ["ec.example.test", "odd.example.test", "api.example.com"]
    );
    assert_eq!(
        links.iter().map(|l| l.in_chain).collect::<Vec<_>>(),
        [true, false, false]
    );
    assert_eq!(end_position(&links), 0);
}

#[test]
fn a_pfx_chain_puts_the_end_certificate_last() {
    let opened = open(&fixture("empty-password-test.pfx"), None).unwrap();
    let links = chain(&opened.certificates);
    assert_eq!(
        names(&opened, &links),
        [
            "Example Root CA",
            "Example Issuing CA G2",
            "api.example.com"
        ]
    );
}

// 5.3 Details.

#[test]
fn the_end_certificate_is_described() {
    let d = one("leaf-test.cert.pem");
    assert_eq!(d.subject, "CN=api.example.com, O=Example Ltd, C=GB");
    assert_eq!(d.issuer, "CN=Example Issuing CA G2, O=Example Ltd, C=GB");
    assert_eq!(
        d.validity,
        "30 Oct 2026, 00:00 UTC to 28 Jan 2027, 23:59 UTC"
    );
    assert_eq!(
        d.alt_names
            .iter()
            .map(|a| (a.kind, a.value.as_str()))
            .collect::<Vec<_>>(),
        [
            ("DNS", "api.example.com"),
            ("DNS", "www.api.example.com"),
            ("DNS", "api-eu.example.com")
        ]
    );
    assert_eq!(d.key, "RSA 2048-bit · signed with SHA-256 and RSA");
    assert_eq!(d.serial, "2A:BA:9E:07:3F:34:C4:76:4A:84:89:C0:14:9C:E3:AD");
    assert_eq!(
        d.extension_summary,
        "Server authentication · not a CA · 4 more"
    );
    assert_eq!(d.extensions.len(), 6);
    assert!(!d.self_signed);
    let bc = d
        .extensions
        .iter()
        .find(|e| e.name == "Basic constraints")
        .unwrap();
    assert!(bc.critical);
    assert_eq!(bc.value, "Not a CA");
    let ku = d.extensions.iter().find(|e| e.name == "Key usage").unwrap();
    assert_eq!(ku.value, "Digital signature, Key encipherment");
    let san = d
        .extensions
        .iter()
        .find(|e| e.name == "Subject alternative name")
        .unwrap();
    assert!(!san.critical);
    assert!(san.value.starts_with("DNS: api.example.com, "));
}

#[test]
fn the_status_describes_only_the_dates() {
    let d = one("leaf-test.cert.pem");
    assert_eq!(
        d.status(DESIGN_NOW).line(DESIGN_NOW),
        ("Valid", "Expires in 42 days, on 28 Jan 2027.".to_owned())
    );
    let later = d.not_after + 3 * 86_400;
    let expired = d.status(later);
    assert!(expired.is_bad());
    assert_eq!(
        expired.line(later),
        ("Expired", "Expired 3 days ago, on 28 Jan 2027.".to_owned())
    );
    let early = d.not_before - 2 * 86_400;
    assert_eq!(
        d.status(early).line(early),
        (
            "Not valid yet",
            "Becomes valid in 2 days, on 30 Oct 2026.".to_owned()
        )
    );
}

#[test]
fn a_root_is_self_signed_and_a_ca() {
    let d = one("root-test.cert.pem");
    assert!(d.self_signed);
    assert_eq!(d.subject, d.issuer);
    assert_eq!(d.extension_summary, "a CA · 3 more");
}

#[test]
fn an_ec_key_and_signature_are_named() {
    let d = one("ec-p256-test.cert.pem");
    assert_eq!(d.key, "EC P-256 · signed with ECDSA and SHA-256");
    assert_eq!(d.subject, "CN=ec.example.test");
}

#[test]
fn an_unknown_extension_is_listed_by_its_identifier() {
    let d = one("unknown-extension-test.cert.pem");
    assert_eq!(d.key, "Ed25519 · signed with Ed25519");
    let odd = d
        .extensions
        .iter()
        .find(|e| e.oid == "1.3.6.1.4.1.55555.1")
        .unwrap();
    assert_eq!(odd.name, "1.3.6.1.4.1.55555.1");
    assert!(!odd.critical);
    // UTF8String "swiss-tool-test".
    assert_eq!(
        odd.value,
        format!("0C:0F:{}", colon_hex(b"swiss-tool-test"))
    );
    // OpenSSL adds a subject key identifier of its own.
    assert_eq!(d.extensions.len(), 3);
    assert_eq!(d.extension_summary, "not a CA · 2 more");
}

#[test]
fn fingerprints_match_openssl() {
    let text = String::from_utf8(fixture("fingerprints-test.txt")).unwrap();
    let mut checked = 0;
    for line in text.lines().filter(|l| !l.trim().is_empty()) {
        let mut parts = line.split_whitespace();
        let (file, alg, expected) = (
            parts.next().unwrap(),
            parts.next().unwrap(),
            parts.next().unwrap(),
        );
        let d = one(file);
        let got = if alg == "sha256" { &d.sha256 } else { &d.sha1 };
        assert_eq!(got, expected, "{file} {alg}");
        checked += 1;
    }
    assert_eq!(checked, 10);
}

#[test]
fn distinguished_names_escape_special_characters() {
    assert_eq!(escape_dn_value("Example, Ltd"), "Example\\, Ltd");
    assert_eq!(escape_dn_value(" lead"), "\\ lead");
    assert_eq!(escape_dn_value("#tag"), "\\#tag");
    assert_eq!(serial(&[0x00, 0x9f]), "9F");
    assert_eq!(serial(&[0x00]), "00");
}
