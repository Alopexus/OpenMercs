//! **The trust roots** for `https://` (ADR 0157, *The trust roots*): the
//! operating system's own **joined by a list built in** (`webpki-roots`,
//! Mozilla's), decided in one place, [`system_roots`].
//!
//! - `SSL_CERT_FILE`, when set, names a PEM bundle that is used alone, on
//!   every system: whoever sets it names exactly what to trust.
//! - Otherwise the system's roots, and each built-in root the system's
//!   lack ([`joined`]):
//!   - **Windows**: the current user's `ROOT` store (which shows the
//!     machine's too) through crypt32, each certificate kept unless its
//!     enhanced key usage leaves out server authentication.
//!   - **Elsewhere** (Linux, the BSDs, macOS): the first PEM bundle of
//!     [`BUNDLES`] that exists and holds a certificate. macOS keeps one at
//!     `/etc/ssl/cert.pem`.
//!
//! Why both: a Windows machine fetches a root it lacks from Windows Update
//! the first time the system's own chain builder meets it (rustls does not
//! use that builder), so a fresh install that has never browsed may lack a
//! public root; the built-in list has it. A Linux system with no CA bundle
//! (a bare container) has no roots of its own; the built-in list is then
//! all it has. The system's stay so a local or corporate authority it
//! trusts is still trusted. A server no root of either vouches for is
//! refused with rustls's plain "invalid peer certificate: UnknownIssuer".

use std::collections::HashSet;
use std::sync::{Arc, OnceLock};

use rustls::RootCertStore;
use rustls::pki_types::{CertificateDer, TrustAnchor};

/// The PEM bundles looked for, in order (Debian and Ubuntu, Fedora and
/// RHEL, openSUSE, older RHEL, Alpine and macOS, FreeBSD).
pub const BUNDLES: &[&str] = &[
    "/etc/ssl/certs/ca-certificates.crt",
    "/etc/pki/tls/certs/ca-bundle.crt",
    "/etc/ssl/ca-bundle.pem",
    "/etc/pki/ca-trust/extracted/pem/tls-ca-bundle.pem",
    "/etc/pki/tls/cacert.pem",
    "/etc/ssl/cert.pem",
    "/usr/local/share/certs/ca-root-nss.crt",
];

/// **The trust roots `https://` uses**, read once and kept: the system's
/// joined by the built-in list, or `SSL_CERT_FILE`'s bundle alone. An
/// error only when `SSL_CERT_FILE` names a bundle with no certificate.
pub fn system_roots() -> Result<Arc<RootCertStore>, String> {
    static ROOTS: OnceLock<Result<Arc<RootCertStore>, String>> = OnceLock::new();
    ROOTS
        .get_or_init(|| {
            let file = std::env::var_os("SSL_CERT_FILE").filter(|v| !v.is_empty());
            roots_from(file.as_deref().map(std::path::Path::new)).map(Arc::new)
        })
        .clone()
}

/// [`system_roots`]' decision, given `SSL_CERT_FILE`'s value.
fn roots_from(ssl_cert_file: Option<&std::path::Path>) -> Result<RootCertStore, String> {
    match ssl_cert_file {
        Some(file) => {
            let mut store = RootCertStore::empty();
            let (added, _unparsed) = store.add_parsable_certificates(pem_bundle(file));
            if added == 0 {
                Err(format!(
                    "no trusted root certificates in SSL_CERT_FILE {} (a PEM bundle, used alone); \
                     unset it to use the system's roots and the built-in list",
                    file.display()
                ))
            } else {
                Ok(store)
            }
        }
        None => Ok(joined(platform())),
    }
}

/// The built-in roots (`webpki-roots`: Mozilla's list, as trust anchors).
#[must_use]
pub fn built_in() -> &'static [TrustAnchor<'static>] {
    webpki_roots::TLS_SERVER_ROOTS
}

/// **The system's roots joined by the built-in list**: every system root
/// rustls parses, then each built-in root whose subject and key the
/// system's do not already hold.
#[must_use]
pub fn joined(system: Vec<CertificateDer<'static>>) -> RootCertStore {
    let mut store = RootCertStore::empty();
    store.add_parsable_certificates(system);
    let missing: Vec<TrustAnchor<'static>> = {
        let held: HashSet<(&[u8], &[u8])> = store
            .roots
            .iter()
            .map(|a| (a.subject.as_ref(), a.subject_public_key_info.as_ref()))
            .collect();
        built_in()
            .iter()
            .filter(|a| !held.contains(&(a.subject.as_ref(), a.subject_public_key_info.as_ref())))
            .cloned()
            .collect()
    };
    store.extend(missing);
    store
}

/// The certificates of a PEM bundle; none when it cannot be read.
#[must_use]
pub fn pem_bundle(path: &std::path::Path) -> Vec<CertificateDer<'static>> {
    use rustls::pki_types::pem::PemObject as _;
    match CertificateDer::pem_file_iter(path) {
        Ok(iter) => iter.filter_map(Result::ok).collect(),
        Err(_) => Vec::new(),
    }
}

/// The platform's own roots: the first of [`BUNDLES`] that holds a
/// certificate, or none.
#[cfg(not(windows))]
fn platform() -> Vec<CertificateDer<'static>> {
    BUNDLES
        .iter()
        .map(|bundle| pem_bundle(std::path::Path::new(bundle)))
        .find(|certs| !certs.is_empty())
        .unwrap_or_default()
}

/// The platform's own roots: the `ROOT` store's.
#[cfg(windows)]
fn platform() -> Vec<CertificateDer<'static>> {
    windows::root_store()
}

#[cfg(windows)]
mod windows {
    use rustls::pki_types::CertificateDer;
    use windows_sys::Win32::Foundation::{CRYPT_E_NOT_FOUND, GetLastError};
    use windows_sys::Win32::Security::Cryptography::{
        CERT_CONTEXT, CTL_USAGE, CertCloseStore, CertEnumCertificatesInStore,
        CertGetEnhancedKeyUsage, CertOpenSystemStoreW,
    };

    /// Server authentication's OID.
    const SERVER_AUTH: &[u8] = b"1.3.6.1.5.5.7.3.1";

    /// **Every certificate of the `ROOT` store** good for a server's
    /// authentication.
    pub fn root_store() -> Vec<CertificateDer<'static>> {
        let name: Vec<u16> = "ROOT\0".encode_utf16().collect();
        let mut out = Vec::new();
        // SAFETY: the store's handle is checked, each context is read only
        // while the enumeration holds it (the next call frees the one
        // before), its bytes copied out, and the store closed once.
        unsafe {
            let store = CertOpenSystemStoreW(0, name.as_ptr());
            if store.is_null() {
                return out;
            }
            let mut ctx: *const CERT_CONTEXT = std::ptr::null();
            loop {
                ctx = CertEnumCertificatesInStore(store, ctx);
                if ctx.is_null() {
                    break;
                }
                let c = &*ctx;
                if c.pbCertEncoded.is_null() || !for_servers(ctx) {
                    continue;
                }
                let der = std::slice::from_raw_parts(c.pbCertEncoded, c.cbCertEncoded as usize);
                out.push(CertificateDer::from(der.to_vec()));
            }
            CertCloseStore(store, 0);
        }
        out
    }

    /// Whether the certificate's enhanced key usage allows a server's
    /// authentication: none stated (every use), or server auth among them
    /// (as `rustls-native-certs` reads it).
    unsafe fn for_servers(ctx: *const CERT_CONTEXT) -> bool {
        let mut size = 0u32;
        // SAFETY: the size query writes `size` alone; the second call is
        // given a buffer of that size, aligned for `CTL_USAGE`, and its
        // identifiers are read only while the buffer lives.
        unsafe {
            if CertGetEnhancedKeyUsage(ctx, 0, std::ptr::null_mut(), &mut size) == 0 {
                return false;
            }
            let words = (size as usize).div_ceil(8).max(1);
            let mut buf = vec![0u64; words];
            let usage = buf.as_mut_ptr().cast::<CTL_USAGE>();
            if CertGetEnhancedKeyUsage(ctx, 0, usage, &mut size) == 0 {
                return false;
            }
            let usage = &*usage;
            if usage.cUsageIdentifier == 0 {
                // None listed: every use when the certificate states none,
                // no use when its properties took them all away.
                return GetLastError() == CRYPT_E_NOT_FOUND as u32;
            }
            let ids = std::slice::from_raw_parts(
                usage.rgpszUsageIdentifier,
                usage.cUsageIdentifier as usize,
            );
            ids.iter().any(|&id| {
                !id.is_null() && std::ffi::CStr::from_ptr(id.cast()).to_bytes() == SERVER_AUTH
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Whether this is Windows, as a value (an assertion on `cfg!` is one
    /// on a constant).
    static WINDOWS: bool = cfg!(windows);

    /// The machine's own roots load and parse and the built-in list joins
    /// them: on this PC the Windows store, on the Linux check the bundle
    /// (a container without one has the built-in list alone). The two
    /// overlap (the public roots every system carries), and an overlap is
    /// held once.
    #[test]
    fn the_systems_roots_load_and_the_built_in_list_joins_them() {
        let mut own = RootCertStore::empty();
        own.add_parsable_certificates(platform());
        if WINDOWS {
            assert!(own.len() >= 10, "only {} roots of Windows' own", own.len());
        }
        let store = roots_from(None).unwrap();
        assert!(store.len() >= built_in().len().max(own.len()));
        if own.is_empty() {
            assert_eq!(store.len(), built_in().len());
        } else {
            assert!(
                store.len() < own.len() + built_in().len(),
                "{} own and {} built in, none held twice, joined {}",
                own.len(),
                built_in().len(),
                store.len()
            );
            // Every root of the system's is kept.
            for a in &own.roots {
                assert!(store.roots.contains(a));
            }
        }
        // Unless SSL_CERT_FILE names a bundle, the kept roots are these.
        if std::env::var_os("SSL_CERT_FILE").is_none_or(|v| v.is_empty()) {
            assert_eq!(system_roots().unwrap().roots, store.roots);
        }
    }

    /// The built-in list is there and holds the roots the master's
    /// certificate on a Cloudflare custom domain chains to.
    #[test]
    fn the_built_in_list_loads() {
        assert!(built_in().len() >= 100, "only {}", built_in().len());
        let has = |name: &[u8]| {
            built_in()
                .iter()
                .any(|a| a.subject.as_ref().windows(name.len()).any(|w| w == name))
        };
        for name in [&b"ISRG Root X1"[..], b"GTS Root R1", b"SSL.com"] {
            assert!(has(name), "{}", String::from_utf8_lossy(name));
        }
        // Joined to nothing (a bare container), it is every root alone.
        assert_eq!(joined(Vec::new()).roots, built_in());
    }

    /// A root of the system's that the built-in list lacks (a local or
    /// corporate authority) joins it, ahead of the built-in ones.
    #[test]
    fn a_system_root_joins_the_built_in_list() {
        let (der, _) = self_signed("OpenMercs local authority");
        let store = joined(vec![der.clone()]);
        assert_eq!(store.len(), built_in().len() + 1);
        let mut alone = RootCertStore::empty();
        alone.add_parsable_certificates([der]);
        assert_eq!(store.roots[0], alone.roots[0]);
        assert_eq!(&store.roots[1..], built_in());
    }

    /// `SSL_CERT_FILE` is used alone, the built-in list left out; a file
    /// with no certificate says so plainly.
    #[test]
    fn ssl_cert_file_is_used_alone() {
        let (der, _) = self_signed("OpenMercs file authority");
        let dir = temp_dir("alone");
        let file = dir.join("bundle.pem");
        std::fs::write(&file, pem_of(&der)).unwrap();
        let store = roots_from(Some(&file)).unwrap();
        assert_eq!(store.len(), 1);
        let empty = dir.join("empty.pem");
        std::fs::write(&empty, "no certificate here\n").unwrap();
        let e = roots_from(Some(&empty)).unwrap_err();
        assert!(
            e.contains("no trusted root certificates in SSL_CERT_FILE") && e.contains("empty.pem"),
            "{e}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_pem_bundle_is_read_and_a_missing_one_is_empty() {
        let (der, _) = self_signed("a.test");
        let pem = format!("junk before\n{}", pem_of(&der));
        let dir = temp_dir("bundle");
        let file = dir.join("bundle.pem");
        std::fs::write(&file, format!("{pem}{pem}")).unwrap();
        let certs = pem_bundle(&file);
        assert_eq!(certs.len(), 2);
        assert_eq!(certs[0].as_ref(), der.as_ref());
        assert!(pem_bundle(&dir.join("none.pem")).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A self-signed certificate authority's certificate, and its key.
    fn self_signed(name: &str) -> (CertificateDer<'static>, rcgen::KeyPair) {
        let key = rcgen::KeyPair::generate().unwrap();
        let mut params = rcgen::CertificateParams::new(vec![name.to_owned()]).unwrap();
        params.is_ca = rcgen::IsCa::Ca(rcgen::BasicConstraints::Unconstrained);
        params
            .distinguished_name
            .push(rcgen::DnType::CommonName, name);
        let cert = params.self_signed(&key).unwrap();
        (cert.der().clone(), key)
    }

    fn temp_dir(what: &str) -> std::path::PathBuf {
        let dir =
            std::env::temp_dir().join(format!("mercs-master-roots-{what}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn pem_of(der: &[u8]) -> String {
        let mut pem = String::from("-----BEGIN CERTIFICATE-----\n");
        for line in base64(der).as_bytes().chunks(64) {
            pem.push_str(std::str::from_utf8(line).unwrap());
            pem.push('\n');
        }
        pem.push_str("-----END CERTIFICATE-----\n");
        pem
    }

    fn base64(bytes: &[u8]) -> String {
        const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut out = String::new();
        for chunk in bytes.chunks(3) {
            let n = chunk
                .iter()
                .enumerate()
                .fold(0u32, |n, (i, &b)| n | u32::from(b) << (16 - 8 * i));
            for i in 0..4 {
                if i <= chunk.len() {
                    out.push(A[(n >> (18 - 6 * i) & 63) as usize] as char);
                } else {
                    out.push('=');
                }
            }
        }
        out
    }
}
