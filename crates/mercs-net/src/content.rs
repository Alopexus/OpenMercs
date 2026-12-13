//! ADDONS preflight over the authenticated, reliable connection, before identity,
//! password proof, loadout or seat allocation. The hello repeats the digest.
//! Prefix is outside the valid three-bit request tags for either endpoint.
use crate::transport::{Client, NetEvent};
use std::time::{Duration, Instant};

pub const QUERY: &[u8] = b"\xffOMC1?";
const RESPONSE: &[u8] = b"\xffOMC1!";
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Offer {
    pub digest: [u8; 32],
    pub summary: String,
}
impl Offer {
    pub fn encode(&self) -> Vec<u8> {
        let mut bytes = RESPONSE.to_vec();
        bytes.extend(self.digest);
        bytes.extend(self.summary.bytes().take(1024));
        bytes
    }
    pub fn check(&self, bytes: &[u8]) -> Result<(), String> {
        let invalid = || "Invalid ADDONS preflight. Check the server version.".to_owned();
        let payload = bytes.strip_prefix(RESPONSE).ok_or_else(invalid)?;
        if !(32..=1056).contains(&payload.len()) || !payload[32..].iter().all(u8::is_ascii_graphic)
        {
            return Err(invalid());
        }
        if payload[..32] == self.digest {
            return Ok(());
        }
        let label = |s: &str| {
            if s.is_empty() {
                "vanilla".to_owned()
            } else {
                s.to_owned()
            }
        };
        Err(format!(
            "ADDONS mismatch. Server requires {} ({}). Local profile {} ({}). Return to ADDONS in the launcher, match the versions and order, then restart.",
            label(&String::from_utf8_lossy(&payload[32..])),
            crate::identity::hex(&payload[..32]),
            label(&self.summary),
            crate::identity::hex(&self.digest)
        ))
    }
    pub fn preflight(&self, client: &Client) -> Result<(), String> {
        client.send_reliable(QUERY.to_vec());
        let end = Instant::now() + Duration::from_secs(8);
        while let Some(left) = end.checked_duration_since(Instant::now()) {
            match client.wait(left) {
                Some(NetEvent::Reliable { bytes, .. }) if !bytes.is_empty() => {
                    return self.check(&bytes);
                }
                Some(NetEvent::Disconnected { reason, .. }) => {
                    return Err(format!(
                        "ADDONS preflight disconnected: {reason}. Check the server version."
                    ));
                }
                None => break,
                _ => {}
            }
        }
        Err("The server did not answer the ADDONS check. Check its version.".into())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preflight_compares_the_digest_and_never_trusts_a_label() {
        let a = Offer::default();
        let b = Offer {
            digest: [7; 32],
            summary: "demo.test@1.0.0".into(),
        };
        assert!(a.check(&a.encode()).is_ok());
        assert!(
            a.check(&b.encode())
                .unwrap_err()
                .contains("demo.test@1.0.0")
        );
        assert!(
            b.check(
                &Offer {
                    digest: [0; 32],
                    ..b.clone()
                }
                .encode()
            )
            .is_err()
        );
        for invalid in [
            vec![],
            QUERY.to_vec(),
            [b.encode(), vec![0]].concat(),
            [b.encode(), vec![b'x'; 1024]].concat(),
        ] {
            assert!(a.check(&invalid).is_err());
        }
    }
}
