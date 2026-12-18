use rune_json::Value;
use zeroize::Zeroizing;

use super::*;
use crate::base64::{self, Alphabet};
use crate::pubkey::PublicKey;

fn json(text: &str) -> Value {
    rune_json::parse(text).unwrap().root().to_value()
}

fn pair(kind: KeyType, bits: u16) -> KeyPair {
    match generate(kind, bits).unwrap() {
        Generated::Pair(pair) => pair,
        Generated::Secret(_) => panic!("a secret"),
    }
}

fn secret(bits: u16) -> Zeroizing<Vec<u8>> {
    match generate(KeyType::Secret, bits).unwrap() {
        Generated::Secret(bytes) => bytes,
        Generated::Pair(_) => panic!("a key pair"),
    }
}

/// One of each kind of key pair, made once for the round-trip tests.
fn pairs() -> Vec<KeyPair> {
    vec![
        pair(KeyType::Rsa, 2048),
        pair(KeyType::Ec, 256),
        pair(KeyType::Ec, 384),
        pair(KeyType::Ed25519, 0),
    ]
}

// 6.1 Generating.

#[test]
fn rsa_keys_have_the_size_asked_for() {
    for bits in [2048, 3072] {
        let key = pair(KeyType::Rsa, bits);
        assert_eq!(key.bits(), bits);
        assert_eq!(key.describe(), format!("RSA {bits}"));
    }
}

/// About 7 seconds with the optimised dev profile for the crypto crates.
#[test]
fn rsa_4096() {
    assert_eq!(pair(KeyType::Rsa, 4096).bits(), 4096);
}

#[test]
fn ec_and_ed25519_keys_are_the_curve_asked_for() {
    assert_eq!(pair(KeyType::Ec, 256).describe(), "EC P-256");
    assert_eq!(pair(KeyType::Ec, 384).describe(), "EC P-384");
    assert_eq!(pair(KeyType::Ed25519, 0).describe(), "Ed25519");
}

#[test]
fn secrets_have_the_length_asked_for() {
    for bits in [128u16, 256, 512] {
        assert_eq!(secret(bits).len(), usize::from(bits / 8));
    }
    assert!(generate(KeyType::Secret, 64).is_err());
    assert!(generate(KeyType::Rsa, 1024).is_err());
    assert!(generate(KeyType::Ec, 521).is_err());
}

#[test]
fn two_generations_differ() {
    let (a, b) = (pair(KeyType::Ed25519, 0), pair(KeyType::Ed25519, 0));
    assert_ne!(
        a.public_text(Format::Pem).unwrap(),
        b.public_text(Format::Pem).unwrap()
    );
    let (a, b) = (pair(KeyType::Ec, 256), pair(KeyType::Ec, 256));
    assert_ne!(
        a.public_text(Format::Pem).unwrap(),
        b.public_text(Format::Pem).unwrap()
    );
    let (a, b) = (pair(KeyType::Rsa, 2048), pair(KeyType::Rsa, 2048));
    assert_ne!(
        a.public_text(Format::Pem).unwrap(),
        b.public_text(Format::Pem).unwrap()
    );
    assert_ne!(*secret(256), *secret(256));
}

#[test]
fn type_choices_have_their_defaults_and_formats() {
    assert_eq!(KeyType::Rsa.default_size(), 3072);
    assert_eq!(KeyType::Ec.default_size(), 256);
    assert_eq!(KeyType::Secret.default_size(), 256);
    assert!(KeyType::Ed25519.sizes().is_empty());
    assert_eq!(KeyType::Ec.size_label(384), "P-384");
    assert_eq!(KeyType::Secret.size_label(512), "512 bits");
    assert_eq!(KeyType::Secret.formats(), &[Format::Hex, Format::Base64]);
    assert_eq!(
        KeyType::Rsa.formats(),
        &[Format::Pem, Format::OpenSsh, Format::Jwk]
    );
}

// 6.2 Exporting.

#[test]
fn the_rfc_7638_example_thumbprint() {
    let n = include_str!("../../tests/fixtures/rfc/rfc7638-3.1.n.txt").trim();
    let required = [
        ("e", "AQAB".to_owned()),
        ("kty", "RSA".to_owned()),
        ("n", n.to_owned()),
    ];
    assert_eq!(
        thumbprint(&required),
        "NzbLsXh8uDCcd-6MNwXF4W_7noWXFZAfHkxZsRGC9Xs"
    );
}

#[test]
fn the_rfc_8037_ed25519_key() {
    let d = base64::decode(
        "nWGxne_9WmC6hEr0kuwsxERJxWl7MmkZcDusAxyuf2A",
        Alphabet::UrlSafe,
    )
    .unwrap();
    let key = KeyPair::Ed25519(ed25519_dalek::SigningKey::from_bytes(
        d.as_slice().try_into().unwrap(),
    ));
    assert_eq!(
        key.kid().unwrap(),
        "kPrK_qmxVWaYVA9wwBF6Iuo3vVzz7TxHCTwXBygrS4k"
    );
    let public = json(&key.public_text(Format::Jwk).unwrap());
    assert_eq!(public.get("kty").and_then(Value::as_str), Some("OKP"));
    assert_eq!(public.get("crv").and_then(Value::as_str), Some("Ed25519"));
    assert_eq!(
        public.get("x").and_then(Value::as_str),
        Some("11qYAYKxCrfVS_7TyWQHOg7hcvPapiMlrwIaaPcHURo")
    );
    assert_eq!(
        public.get("kid").and_then(Value::as_str),
        Some("kPrK_qmxVWaYVA9wwBF6Iuo3vVzz7TxHCTwXBygrS4k")
    );
    assert!(public.get("d").is_none());
    let private = json(&key.private_text(Format::Jwk).unwrap());
    assert_eq!(
        private.get("d").and_then(Value::as_str),
        Some("nWGxne_9WmC6hEr0kuwsxERJxWl7MmkZcDusAxyuf2A")
    );
}

/// The public key every format describes, through `pubkey` and `ssh-key`.
#[test]
fn every_format_round_trips_to_the_same_public_key() {
    for key in pairs() {
        let name = key.describe();
        let pem = key.public_text(Format::Pem).unwrap();
        assert!(pem.starts_with("-----BEGIN PUBLIC KEY-----\n"), "{name}");
        let from_pem = PublicKey::from_pem(&pem).unwrap();
        let from_jwk = PublicKey::from_jwk(&json(&key.public_text(Format::Jwk).unwrap())).unwrap();
        assert_eq!(from_pem, from_jwk, "{name}: PEM and JWK");

        // OpenSSH: the public line and the private key agree.
        let line = key.public_text(Format::OpenSsh).unwrap();
        let prefix = match key.bits() {
            256 => "ecdsa-sha2-nistp256 ",
            384 => "ecdsa-sha2-nistp384 ",
            255 => "ssh-ed25519 ",
            _ => "ssh-rsa ",
        };
        assert!(line.starts_with(prefix), "{name}: {line}");
        let public = ssh_key::PublicKey::from_openssh(line.trim()).unwrap();
        let private_text = key.private_text(Format::OpenSsh).unwrap();
        assert!(private_text.starts_with("-----BEGIN OPENSSH PRIVATE KEY-----\n"));
        let private = ssh_key::PrivateKey::from_openssh(private_text.as_bytes()).unwrap();
        assert!(!private.is_encrypted());
        assert_eq!(
            private.public_key().key_data(),
            public.key_data(),
            "{name}: OpenSSH"
        );

        // PKCS#8: the private key decodes to the same public key.
        let pkcs8 = key.private_text(Format::Pem).unwrap();
        assert!(pkcs8.starts_with("-----BEGIN PRIVATE KEY-----\n"), "{name}");
        let back = match &key {
            KeyPair::Rsa(_) => {
                use rsa::pkcs8::DecodePrivateKey;
                KeyPair::Rsa(Box::new(rsa::PrivateKey::from_pkcs8_pem(&pkcs8).unwrap()))
            }
            KeyPair::P256(_) => {
                use p256::pkcs8::DecodePrivateKey;
                KeyPair::P256(p256::SecretKey::from_pkcs8_pem(&pkcs8).unwrap())
            }
            KeyPair::P384(_) => {
                use p384::pkcs8::DecodePrivateKey;
                KeyPair::P384(p384::SecretKey::from_pkcs8_pem(&pkcs8).unwrap())
            }
            KeyPair::Ed25519(_) => {
                use ed25519_dalek::pkcs8::DecodePrivateKey;
                KeyPair::Ed25519(ed25519_dalek::SigningKey::from_pkcs8_pem(&pkcs8).unwrap())
            }
        };
        assert_eq!(
            back.public_text(Format::Pem).unwrap(),
            pem,
            "{name}: PKCS#8"
        );

        // JWK: the private JWK repeats the public members and adds the private ones.
        let public_jwk = json(&key.public_text(Format::Jwk).unwrap());
        let private_jwk = json(&key.private_text(Format::Jwk).unwrap());
        assert_eq!(
            public_jwk.get("kid").and_then(Value::as_str),
            Some(key.kid().unwrap().as_str())
        );
        for member in ["kty", "kid", "crv", "x", "y", "n", "e"] {
            assert_eq!(
                public_jwk.get(member),
                private_jwk.get(member),
                "{name}: {member}"
            );
        }
        assert!(private_jwk.get("d").is_some(), "{name}");
        assert!(public_jwk.get("d").is_none(), "{name}");
    }
}

#[test]
fn an_rsa_private_jwk_has_every_crt_member() {
    let key = pair(KeyType::Rsa, 2048);
    let jwk = json(&key.private_text(Format::Jwk).unwrap());
    for member in ["d", "p", "q", "dp", "dq", "qi"] {
        let value = jwk
            .get(member)
            .and_then(Value::as_str)
            .unwrap_or_else(|| panic!("{member}"));
        assert!(
            !value.starts_with("AA"),
            "{member} has no leading zero byte"
        );
    }
    assert_eq!(jwk.get("e").and_then(Value::as_str), Some("AQAB"));
}

#[test]
fn an_ec_private_jwk_d_is_the_full_scalar() {
    let key = pair(KeyType::Ec, 384);
    let jwk = json(&key.private_text(Format::Jwk).unwrap());
    let d = base64::decode(
        jwk.get("d").and_then(Value::as_str).unwrap(),
        Alphabet::UrlSafe,
    )
    .unwrap();
    assert_eq!(d.len(), 48);
    assert_eq!(jwk.get("crv").and_then(Value::as_str), Some("P-384"));
}

#[test]
fn secrets_are_hex_or_padded_base64() {
    let bytes = secret(256);
    let hex = secret_text(&bytes, Format::Hex);
    assert_eq!(hex.len(), 64);
    assert!(
        hex.chars()
            .all(|c| c.is_ascii_digit() || ('a'..='f').contains(&c))
    );
    let b64 = secret_text(&bytes, Format::Base64);
    assert_eq!(b64.len(), 44);
    assert!(b64.ends_with('='));
    assert_eq!(base64::decode(&b64, Alphabet::Standard).unwrap(), *bytes);
}

#[test]
fn suggested_file_names() {
    let ed = pair(KeyType::Ed25519, 0);
    assert_eq!(ed.file_name(Format::OpenSsh, true), "id_ed25519");
    assert_eq!(ed.file_name(Format::OpenSsh, false), "id_ed25519.pub");
    assert_eq!(ed.file_name(Format::Jwk, false), "ed25519-public.json");
    let ec = pair(KeyType::Ec, 256);
    assert_eq!(ec.file_name(Format::OpenSsh, true), "id_ecdsa");
    assert_eq!(ec.file_name(Format::Pem, true), "ec-p256-private.pem");
    let rsa = pair(KeyType::Rsa, 2048);
    assert_eq!(rsa.file_name(Format::Pem, true), "rsa-2048-private.pem");
    assert_eq!(rsa.file_name(Format::OpenSsh, false), "id_rsa.pub");
    assert_eq!(SECRET_FILE_NAME, "secret.txt");
}

#[test]
fn debug_output_never_shows_the_private_key() {
    let key = pair(KeyType::Ed25519, 0);
    assert_eq!(format!("{key:?}"), "KeyPair(Ed25519)");
}
