//! Identities: the player's keypair and the server's certificate.
//!
//! **A player** is a display name and an Ed25519 keypair the client makes
//! on first run and keeps (the owner's answer: no accounts). The client
//! proves it holds the key by signing the connection's exported keying
//! material ([`proof_message`]), which binds the proof to that one TLS
//! session, so a recorded proof cannot be replayed on another connection.
//!
//! **A server** generates a self-signed certificate on first run and keeps
//! it ([`ServerCert`]). Its SHA-256 fingerprint is what the master server
//! lists beside the address and what a LAN discovery reply carries; a
//! client that knows it refuses any other certificate.

use std::fs;
use std::io;
use std::path::Path;

use ring::rand::SystemRandom;
use ring::signature::{ED25519, Ed25519KeyPair, KeyPair, UnparsedPublicKey};

use crate::bits::{BitReader, BitWriter};

/// The label for the exported keying material the identity proof signs.
pub const PROOF_LABEL: &[u8] = b"mercs-net identity proof v1";

/// What the client signs: a fixed prefix and the connection's 32 bytes of
/// exported keying material.
pub fn proof_message(keying_material: &[u8; 32]) -> Vec<u8> {
    [PROOF_LABEL, &keying_material[..]].concat()
}

/// The label of [`password_proof`].
pub const PASSWORD_LABEL: &[u8] = b"mercs-net server password v1";

/// **A server's password, proved over one connection** (ADR 0143): the
/// SHA-256 of a fixed prefix, the connection's keying material and the
/// password, so the password never crosses the wire and a proof heard on
/// one connection is worth nothing on another; all zeros for no password.
#[must_use]
pub fn password_proof(keying_material: &[u8; 32], password: &str) -> [u8; 32] {
    if password.is_empty() {
        return [0; 32];
    }
    sha256(&[PASSWORD_LABEL, &keying_material[..], password.as_bytes()].concat())
}

/// A player's keypair.
pub struct Identity {
    pkcs8: Vec<u8>,
    pair: Ed25519KeyPair,
}

impl std::fmt::Debug for Identity {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Identity")
            .field("public_key", &self.public_key())
            .finish_non_exhaustive()
    }
}

fn invalid(e: impl std::fmt::Display) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, e.to_string())
}

impl Identity {
    pub fn generate() -> io::Result<Self> {
        let rng = SystemRandom::new();
        let pkcs8 = Ed25519KeyPair::generate_pkcs8(&rng).map_err(invalid)?;
        Self::from_pkcs8(pkcs8.as_ref())
    }

    pub fn from_pkcs8(bytes: &[u8]) -> io::Result<Self> {
        let pair = Ed25519KeyPair::from_pkcs8(bytes).map_err(invalid)?;
        Ok(Self {
            pkcs8: bytes.to_vec(),
            pair,
        })
    }

    /// The key at `path`, or a new one written there.
    pub fn load_or_create(path: &Path) -> io::Result<Self> {
        match fs::read(path) {
            Ok(bytes) => Self::from_pkcs8(&bytes),
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                let id = Self::generate()?;
                if let Some(dir) = path.parent() {
                    fs::create_dir_all(dir)?;
                }
                fs::write(path, &id.pkcs8)?;
                Ok(id)
            }
            Err(e) => Err(e),
        }
    }

    pub fn public_key(&self) -> [u8; 32] {
        self.pair
            .public_key()
            .as_ref()
            .try_into()
            .expect("an Ed25519 public key is 32 bytes")
    }

    pub fn sign(&self, message: &[u8]) -> [u8; 64] {
        self.pair
            .sign(message)
            .as_ref()
            .try_into()
            .expect("an Ed25519 signature is 64 bytes")
    }

    /// The proof for a connection with this keying material.
    pub fn prove(&self, keying_material: &[u8; 32]) -> [u8; 64] {
        self.sign(&proof_message(keying_material))
    }
}

pub fn verify(public_key: &[u8; 32], message: &[u8], signature: &[u8; 64]) -> bool {
    UnparsedPublicKey::new(&ED25519, public_key)
        .verify(message, signature)
        .is_ok()
}

/// Check a client's proof against the server's side of the same keying
/// material.
pub fn verify_proof(public_key: &[u8; 32], keying_material: &[u8; 32], proof: &[u8; 64]) -> bool {
    verify(public_key, &proof_message(keying_material), proof)
}

/// SHA-256.
pub fn sha256(bytes: &[u8]) -> [u8; 32] {
    ring::digest::digest(&ring::digest::SHA256, bytes)
        .as_ref()
        .try_into()
        .expect("SHA-256 is 32 bytes")
}

/// A server's self-signed certificate and its private key, both DER.
#[derive(Clone)]
pub struct ServerCert {
    pub cert_der: Vec<u8>,
    pub key_der: Vec<u8>,
}

impl std::fmt::Debug for ServerCert {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ServerCert")
            .field("fingerprint", &hex(&self.fingerprint()))
            .finish_non_exhaustive()
    }
}

/// Lower-case hexadecimal, for fingerprints in logs and listings.
pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

impl ServerCert {
    pub fn generate() -> io::Result<Self> {
        let ck =
            rcgen::generate_simple_self_signed(vec!["mercs-server".to_owned()]).map_err(invalid)?;
        Ok(Self {
            cert_der: ck.cert.der().to_vec(),
            key_der: ck.key_pair.serialize_der(),
        })
    }

    /// SHA-256 of the certificate's DER: what a client pins.
    pub fn fingerprint(&self) -> [u8; 32] {
        sha256(&self.cert_der)
    }

    /// The certificate at `path`, or a new one written there.
    pub fn load_or_create(path: &Path) -> io::Result<Self> {
        match fs::read(path) {
            Ok(bytes) => {
                let mut r = BitReader::new(&bytes);
                let cert_der = r.read_bytes(64 * 1024).map_err(invalid)?;
                let key_der = r.read_bytes(64 * 1024).map_err(invalid)?;
                Ok(Self { cert_der, key_der })
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                let c = Self::generate()?;
                let mut w = BitWriter::new();
                w.write_bytes(&c.cert_der);
                w.write_bytes(&c.key_der);
                if let Some(dir) = path.parent() {
                    fs::create_dir_all(dir)?;
                }
                fs::write(path, w.finish())?;
                Ok(c)
            }
            Err(e) => Err(e),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_proof_verifies_only_for_its_key_and_its_connection() {
        let a = Identity::generate().unwrap();
        let b = Identity::generate().unwrap();
        let ekm = [7u8; 32];
        let proof = a.prove(&ekm);
        assert!(verify_proof(&a.public_key(), &ekm, &proof));
        assert!(!verify_proof(&b.public_key(), &ekm, &proof), "another key");
        assert!(
            !verify_proof(&a.public_key(), &[8u8; 32], &proof),
            "another connection"
        );
        let mut bad = proof;
        bad[0] ^= 1;
        assert!(!verify_proof(&a.public_key(), &ekm, &bad));
    }

    #[test]
    fn identities_and_certificates_persist() {
        let dir = std::env::temp_dir().join(format!("mercs-net-id-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let key = dir.join("pilot.key");
        let a = Identity::load_or_create(&key).unwrap();
        let b = Identity::load_or_create(&key).unwrap();
        assert_eq!(a.public_key(), b.public_key());
        let cert = dir.join("server.cert");
        let c = ServerCert::load_or_create(&cert).unwrap();
        let d = ServerCert::load_or_create(&cert).unwrap();
        assert_eq!(c.fingerprint(), d.fingerprint());
        assert_ne!(
            c.fingerprint(),
            ServerCert::generate().unwrap().fingerprint()
        );
        let _ = fs::remove_dir_all(&dir);
    }
}
