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
