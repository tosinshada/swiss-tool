//! Acceptance checks against OpenSSL and `ssh-keygen`. They need both tools on `PATH` (or named
//! by the `OPENSSL` and `SSH_KEYGEN` environment variables), so they are ignored by default:
//!
//!     cargo test -p swiss-core --test acceptance -- --ignored
//!
//! Certificate fingerprints are checked against `openssl x509 -fingerprint` output saved by
//! `scripts/make-fixtures.ps1`, in `certificate::tests::fingerprints_match_openssl`.

use std::path::{Path, PathBuf};
use std::process::Command;

use swiss_core::keys::{self, Format, Generated, KeyPair, KeyType};

fn tool(var: &str, default: &str) -> String {
    std::env::var(var).unwrap_or_else(|_| default.to_owned())
}

struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Scratch {
        let dir = std::env::temp_dir().join(format!(
            "swiss-core-acceptance-{}-{name}",
            std::process::id()
        ));
        std::fs::remove_dir_all(&dir).ok();
        std::fs::create_dir_all(&dir).unwrap();
        Scratch(dir)
    }

    fn write(&self, name: &str, text: &str) -> PathBuf {
        let path = self.0.join(name);
        std::fs::write(&path, text).unwrap();
        path
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).ok();
    }
}

/// Runs a tool and returns its standard output, failing with everything it said otherwise.
fn run(program: &str, args: &[&str], file: &Path) -> String {
    let out = Command::new(program)
        .args(args)
        .arg(file)
        .output()
        .unwrap_or_else(|e| panic!("could not run {program}: {e}"));
    let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        out.status.success(),
        "{program} {args:?} failed: {stdout}{stderr}"
    );
    stdout + &stderr
}

fn pairs() -> Vec<KeyPair> {
    [
        (KeyType::Rsa, 2048),
        (KeyType::Rsa, 3072),
        (KeyType::Ec, 256),
        (KeyType::Ec, 384),
        (KeyType::Ed25519, 255),
    ]
    .into_iter()
    .map(|(kind, bits)| match keys::generate(kind, bits).unwrap() {
        Generated::Pair(pair) => pair,
        Generated::Secret(_) => unreachable!(),
    })
    .collect()
}

fn slug(pair: &KeyPair) -> String {
    pair.describe().to_lowercase().replace([' ', '-'], "")
}

#[test]
#[ignore = "needs OpenSSL on PATH"]
fn pem_keys_pass_openssl_pkey_check() {
    let openssl = tool("OPENSSL", "openssl");
    let dir = Scratch::new("pem");
    for pair in pairs() {
        let name = slug(&pair);
        let private = dir.write(
            &format!("{name}.pem"),
            &pair.private_text(Format::Pem).unwrap(),
        );
        let said = run(&openssl, &["pkey", "-check", "-noout", "-in"], &private);
        assert!(said.contains("valid"), "{name}: {said}");

        // The public key OpenSSL derives is the one the generator shows.
        let derived = run(&openssl, &["pkey", "-pubout", "-in"], &private);
        assert_eq!(
            derived.replace("\r\n", "\n"),
            pair.public_text(Format::Pem).unwrap(),
            "{name}"
        );
        let public = dir.write(
            &format!("{name}.pub.pem"),
            &pair.public_text(Format::Pem).unwrap(),
        );
        run(&openssl, &["pkey", "-pubin", "-noout", "-in"], &public);
    }
}

#[test]
#[ignore = "needs ssh-keygen on PATH"]
fn openssh_keys_pass_ssh_keygen() {
    let ssh_keygen = tool("SSH_KEYGEN", "ssh-keygen");
    let dir = Scratch::new("ssh");
    for pair in pairs() {
        let name = slug(&pair);
        let public = pair.public_text(Format::OpenSsh).unwrap();
        let private = dir.write(
            &format!("id_{name}"),
            &pair.private_text(Format::OpenSsh).unwrap(),
        );

        // `-y` reads the private key and prints its public half.
        let derived = run(&ssh_keygen, &["-y", "-f"], &private);
        let first_two = |line: &str| {
            line.split_whitespace()
                .take(2)
                .collect::<Vec<_>>()
                .join(" ")
        };
        assert_eq!(first_two(&derived), first_two(&public), "{name}");

        // `-l` gives the size and type of the public key.
        let public_path = dir.write(&format!("id_{name}.pub"), &public);
        let listed = run(&ssh_keygen, &["-l", "-f"], &public_path);
        let (bits, kind) = match pair.kind() {
            KeyType::Rsa => (pair.bits().to_string(), "(RSA)"),
            KeyType::Ec => (pair.bits().to_string(), "(ECDSA)"),
            _ => ("256".to_owned(), "(ED25519)"),
        };
        assert!(
            listed.starts_with(&format!("{bits} SHA256:")),
            "{name}: {listed}"
        );
        assert!(listed.trim_end().ends_with(kind), "{name}: {listed}");
    }
}

/// Creates tokens and has OpenSSL (RS, PS, ES and EdDSA) and Python's `hmac` (HS) check them, so
/// signing is not only checked by this app's own verifying.
#[test]
#[ignore = "needs OpenSSL and Python on PATH"]
fn created_tokens_pass_openssl_and_python() {
    use swiss_core::base64::{Alphabet, decode};
    use swiss_core::jwt::{self, SecretEncoding};

    let dir = Scratch::new("jwt");
    let openssl = tool("OPENSSL", "openssl");
    let python = tool("PYTHON", "python");
    let claims = jwt::claims(r#"{"sub": "test", "iat": 1797532200}"#).unwrap();
    let secret = "a secret of more than sixty-four bytes, so that it suits every HS algorithm";
    let pairs = pairs();
    for alg in jwt::ALGORITHMS {
        let bits = &alg[2..];
        let pair = pairs.iter().find(|p| match &alg[..2] {
            "RS" | "PS" => p.kind() == KeyType::Rsa,
            "ES" => p.kind() == KeyType::Ec && p.bits().to_string() == bits,
            "Ed" => p.kind() == KeyType::Ed25519,
            _ => false,
        });
        let text = match pair {
            Some(pair) => pair.private_text(Format::Pem).unwrap().to_string(),
            None => secret.to_owned(),
        };
        let key = jwt::read_signing_key(alg, &text, SecretEncoding::Text).unwrap();
        let token = jwt::create(alg, "JWT", "", &claims, &key).unwrap();
        let (input, signature) = token.rsplit_once('.').unwrap();
        let input_path = dir.write(&format!("{alg}.txt"), input);
        let Some(pair) = pair else {
            let script = "import base64,hashlib,hmac,sys;d=open(sys.argv[3],'rb').read();\
                s=hmac.new(sys.argv[2].encode(),d,getattr(hashlib,'sha'+sys.argv[1])).digest();\
                print(base64.urlsafe_b64encode(s).decode().rstrip('='))";
            let made = run(&python, &["-c", script, bits, secret], &input_path);
            assert_eq!(made.trim(), signature, "{alg}");
            continue;
        };
        let mut raw = decode(signature, Alphabet::UrlSafe).unwrap();
        if alg.starts_with("ES") {
            raw = der_signature(&raw);
        }
        let signature_path = dir.0.join(format!("{alg}.sig"));
        std::fs::write(&signature_path, raw).unwrap();
        let public = dir.write(
            &format!("{alg}.pub.pem"),
            &pair.public_text(Format::Pem).unwrap(),
        );
        let (public, signature_path) = (public.to_str().unwrap(), signature_path.to_str().unwrap());
        let digest = format!("sha{bits}");
        let mut args = vec!["pkeyutl", "-verify", "-pubin", "-inkey", public];
        args.extend(["-sigfile", signature_path, "-rawin"]);
        if alg != "EdDSA" {
            args.extend(["-digest", &digest]);
        }
        if alg.starts_with("PS") {
            args.extend(["-pkeyopt", "rsa_padding_mode:pss"]);
            args.extend(["-pkeyopt", "rsa_pss_saltlen:digest"]);
        }
        args.push("-in");
        let said = run(&openssl, &args, &input_path);
        assert!(said.contains("Verified Successfully"), "{alg}: {said}");
    }
}

/// OpenSSL reads ECDSA signatures as DER: a sequence of two integers.
fn der_signature(raw: &[u8]) -> Vec<u8> {
    let integer = |half: &[u8]| {
        let start = half.iter().position(|b| *b != 0).unwrap_or(half.len() - 1);
        let mut value = half[start..].to_vec();
        if value[0] >= 0x80 {
            value.insert(0, 0);
        }
        [vec![2, value.len() as u8], value].concat()
    };
    let (r, s) = raw.split_at(raw.len() / 2);
    let body = [integer(r), integer(s)].concat();
    [vec![0x30, body.len() as u8], body].concat()
}
