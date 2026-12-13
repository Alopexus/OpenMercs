//! **The signature** of a server's calls (PROTOCOL.md, *Signing*):
//! HMAC-SHA-256, keyed with the secret's 32 bytes, over the scheme's name,
//! the method, the path, the timestamp and the body's SHA-256, through
//! `ring`.

use ring::{digest, hmac};

/// The scheme's name, the string to sign's first line.
pub const SCHEME: &str = "OPENMERCS-MASTER-1";

/// Lower-case hex.
#[must_use]
pub fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    bytes.iter().fold(String::new(), |mut s, b| {
        let _ = write!(s, "{b:02x}");
        s
    })
}

/// 64 hex digits (either case) as 32 bytes.
#[must_use]
pub fn unhex32(text: &str) -> Option<[u8; 32]> {
    if text.len() != 64 {
        return None;
    }
    let mut out = [0u8; 32];
    for (i, pair) in text.as_bytes().chunks(2).enumerate() {
        let s = std::str::from_utf8(pair).ok()?;
        out[i] = u8::from_str_radix(s, 16).ok()?;
    }
    Some(out)
}

/// **The string to sign.**
#[must_use]
pub fn string_to_sign(method: &str, path: &str, timestamp: &str, body: &[u8]) -> String {
    let body_hash = hex(digest::digest(&digest::SHA256, body).as_ref());
    format!(
        "{SCHEME}\n{}\n{path}\n{timestamp}\n{body_hash}",
        method.to_ascii_uppercase()
    )
}

/// **The signature**: hex(HMAC-SHA-256(secret, string to sign)).
#[must_use]
pub fn signature(
    secret: &[u8; 32],
    method: &str,
    path: &str,
    timestamp: &str,
    body: &[u8],
) -> String {
    let key = hmac::Key::new(hmac::HMAC_SHA256, secret);
    let text = string_to_sign(method, path, timestamp, body);
    hex(hmac::sign(&key, text.as_bytes()).as_ref())
}

/// Whether `signature` (hex) is the right one, compared in constant time
/// (for a stand-in master that checks what it is sent).
#[must_use]
pub fn verify(
    secret: &[u8; 32],
    method: &str,
    path: &str,
    timestamp: &str,
    body: &[u8],
    signature: &str,
) -> bool {
    let Some(tag) = unhex32(signature) else {
        return false;
    };
    let key = hmac::Key::new(hmac::HMAC_SHA256, secret);
    let text = string_to_sign(method, path, timestamp, body);
    hmac::verify(&key, text.as_bytes(), &tag).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **PROTOCOL.md's test vector** (also `test/signed.test.ts`).
    #[test]
    fn the_protocols_test_vector() {
        let secret =
            unhex32("000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f").unwrap();
        let path = "/v1/servers/0123456789abcdef0123456789abcdef";
        let body = br#"{"players":3,"map":"luthien","state":"playing","reached":true}"#;
        assert_eq!(
            hex(digest::digest(&digest::SHA256, body).as_ref()),
            "cd7fab03f9942d88d037df2d05ce280abbbfa996fd859f4992704437a2a78626"
        );
        let sig = signature(&secret, "PUT", path, "1700000000000", body);
        assert_eq!(
            sig,
            "2195d66c07cacfe0198505555cc12c8cd3c844c226e57edf4dddda20c8242897"
        );
        assert!(verify(&secret, "put", path, "1700000000000", body, &sig));
        assert!(!verify(&secret, "PUT", path, "1700000000001", body, &sig));
        assert!(!verify(
            &secret,
            "DELETE",
            path,
            "1700000000000",
            body,
            &sig
        ));
    }

    /// The vector's figures as they stand in PROTOCOL.md, so the document
    /// and this test cannot part.
    #[test]
    fn the_vector_is_the_documents() {
        let protocol = include_str!("../../../tools/master-server/PROTOCOL.md");
        for figure in [
            "000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f",
            "cd7fab03f9942d88d037df2d05ce280abbbfa996fd859f4992704437a2a78626",
            "2195d66c07cacfe0198505555cc12c8cd3c844c226e57edf4dddda20c8242897",
            r#"{"players":3,"map":"luthien","state":"playing","reached":true}"#,
            "timestamp 1700000000000",
        ] {
            assert!(protocol.contains(figure), "{figure}");
        }
    }

    /// An empty body hashes the empty string (a removal).
    #[test]
    fn an_empty_body_hashes_nothing() {
        assert!(
            string_to_sign("delete", "/v1/servers/x", "1", b"")
                .ends_with("\ne3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855")
        );
        assert!(
            string_to_sign("delete", "/v1/servers/x", "1", b"")
                .starts_with("OPENMERCS-MASTER-1\nDELETE\n/v1/servers/x\n1\n")
        );
        assert_eq!(unhex32("zz"), None);
        assert_eq!(unhex32(&"AB".repeat(32)), Some([0xab; 32]));
    }
}
