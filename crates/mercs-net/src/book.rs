//! Direct connect, and the client's book of recent and favourite servers
//! (the plan's *On a LAN*: "Direct connect by address and port, for
//! networks that drop broadcast, and a list of recent and favourite
//! servers").
//!
//! [`parse_address`] reads what a player types (`192.168.7.224`,
//! `host:47100`, `[fe80::1]:47100`), the game port being the default.
//! [`connect_direct`] connects with the certificate pinned when the book
//! knows the server's fingerprint (from a LAN reply, the listing or an
//! earlier connection) and **records the fingerprint on first use**
//! otherwise, so a server that later presents another certificate is
//! refused until the player forgets the old one.
//!
//! [`ServerBook`] is a small UTF-8 text file the client keeps, one server a
//! line: `kind`, address, fingerprint (hex or `-`), the Unix time last
//! used and the name, separated by tabs.

use std::fs;
use std::io;
use std::net::{SocketAddr, ToSocketAddrs};
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::discovery::GAME_PORT;
use crate::identity::hex;
use crate::transport::{Client, TransportOptions};

/// Recent servers kept, most recent first.
pub const MAX_RECENT: usize = 20;
/// Favourites kept.
pub const MAX_FAVOURITES: usize = 100;

/// An address as typed, made canonical: `host:port`, the game port added
/// when none is given, an IPv6 literal in brackets, a host name in lower
/// case.
pub fn canonical_address(text: &str) -> io::Result<String> {
    let t = text.trim();
    let bad = || {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("{t:?} is not an address"),
        )
    };
    if t.is_empty() || t.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err(bad());
    }
    if let Ok(a) = t.parse::<SocketAddr>() {
        return Ok(a.to_string());
    }
    if let Ok(ip) = t.parse::<std::net::IpAddr>() {
        return Ok(SocketAddr::new(ip, GAME_PORT).to_string());
    }
    if t.starts_with('[') {
        let inner = t.strip_prefix('[').and_then(|r| r.strip_suffix(']'));
        let ip = inner
            .and_then(|i| i.parse::<std::net::Ipv6Addr>().ok())
            .ok_or_else(bad)?;
        return Ok(SocketAddr::new(ip.into(), GAME_PORT).to_string());
    }
    let (host, port) = match t.rsplit_once(':') {
        Some((h, p)) => (h, p.parse::<u16>().map_err(|_| bad())?),
        None => (t, GAME_PORT),
    };
    let host_ok = !host.is_empty()
        && host
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '.' || c == '_');
    if !host_ok || port == 0 {
        return Err(bad());
    }
    Ok(format!("{}:{port}", host.to_ascii_lowercase()))
}

/// What a player typed, resolved to a socket address (the first, IPv4
/// preferred).
pub fn parse_address(text: &str) -> io::Result<SocketAddr> {
    let canonical = canonical_address(text)?;
    let all: Vec<SocketAddr> = canonical.to_socket_addrs()?.collect();
    all.iter()
        .find(|a| a.is_ipv4())
        .or(all.first())
        .copied()
        .ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::NotFound,
                format!("{canonical} has no address"),
            )
        })
}

/// One server in the book.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Saved {
    /// [`canonical_address`].
    pub address: String,
    pub name: String,
    pub fingerprint: Option<[u8; 32]>,
    /// Unix seconds.
    pub last_used: u64,
}

/// The client's recent and favourite servers.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ServerBook {
    pub recent: Vec<Saved>,
    pub favourites: Vec<Saved>,
}

fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or(Duration::ZERO)
        .as_secs()
}

fn unhex32(s: &str) -> Option<[u8; 32]> {
    if s.len() != 64 || !s.is_ascii() {
        return None;
    }
    let mut out = [0u8; 32];
    for (i, b) in out.iter_mut().enumerate() {
        *b = u8::from_str_radix(&s[2 * i..2 * i + 2], 16).ok()?;
    }
    Some(out)
}

/// A name safe to keep on one tab-separated line.
fn clean_name(name: &str) -> String {
    name.chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect::<String>()
        .trim()
        .chars()
        .take(64)
        .collect()
}

impl ServerBook {
    /// The book at `path`; an empty one if there is no file. Lines it
    /// cannot read are skipped.
    pub fn load(path: &Path) -> io::Result<Self> {
        let text = match fs::read_to_string(path) {
            Ok(t) => t,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(e) => return Err(e),
        };
        let mut book = Self::default();
        for line in text.lines() {
            if line.starts_with('#') || line.trim().is_empty() {
                continue;
            }
            let f: Vec<&str> = line.splitn(5, '\t').collect();
            if f.len() < 4 {
                continue;
            }
            let Ok(address) = canonical_address(f[1]) else {
                continue;
            };
            let saved = Saved {
                address,
                fingerprint: unhex32(f[2]),
                last_used: f[3].parse().unwrap_or(0),
                name: clean_name(f.get(4).copied().unwrap_or("")),
            };
            match f[0] {
                "recent" if book.recent.len() < MAX_RECENT => book.recent.push(saved),
                "favourite" if book.favourites.len() < MAX_FAVOURITES => {
                    book.favourites.push(saved)
                }
                _ => {}
            }
        }
        Ok(book)
    }

    /// Write the book to `path` (through a temporary file, so a crash
    /// leaves the old one).
    pub fn save(&self, path: &Path) -> io::Result<()> {
        let mut out = String::from(
            "# OpenMercs servers: kind, address, fingerprint, last used (Unix), name\n",
        );
        for (kind, list) in [("favourite", &self.favourites), ("recent", &self.recent)] {
            for s in list {
                let fp = s.fingerprint.map_or_else(|| "-".to_owned(), |f| hex(&f));
                out.push_str(&format!(
                    "{kind}\t{}\t{fp}\t{}\t{}\n",
                    s.address,
                    s.last_used,
                    clean_name(&s.name)
                ));
            }
        }
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        let tmp = path.with_extension("tmp");
        fs::write(&tmp, out)?;
        fs::rename(&tmp, path)
    }

    fn entries_mut(&mut self) -> impl Iterator<Item = &mut Saved> {
        self.favourites.iter_mut().chain(self.recent.iter_mut())
    }

    /// The fingerprint pinned for `address`, if any.
    pub fn fingerprint(&self, address: &str) -> Option<[u8; 32]> {
        let a = canonical_address(address).ok()?;
        self.favourites
            .iter()
            .chain(&self.recent)
            .find(|s| s.address == a)
            .and_then(|s| s.fingerprint)
    }

    /// Pin `fingerprint` for `address` (from a LAN reply or the listing).
    pub fn pin(&mut self, address: &str, fingerprint: [u8; 32]) -> io::Result<()> {
        let a = canonical_address(address)?;
        for s in self.entries_mut().filter(|s| s.address == a) {
            s.fingerprint = Some(fingerprint);
        }
        Ok(())
    }

    /// Forget the fingerprint for `address`: the next connection takes
    /// whatever certificate the server presents (a server reinstalled).
    pub fn forget_fingerprint(&mut self, address: &str) -> io::Result<()> {
        let a = canonical_address(address)?;
        for s in self.entries_mut().filter(|s| s.address == a) {
            s.fingerprint = None;
        }
        Ok(())
    }

    /// A connection made: `address` to the front of the recent list, with
    /// its name and fingerprint (also on a favourite of that address).
    pub fn used(&mut self, address: &str, name: &str, fingerprint: [u8; 32]) -> io::Result<()> {
        let a = canonical_address(address)?;
        let now = unix_now();
        self.recent.retain(|s| s.address != a);
        self.recent.insert(
            0,
            Saved {
                address: a.clone(),
                name: clean_name(name),
                fingerprint: Some(fingerprint),
                last_used: now,
            },
        );
        self.recent.truncate(MAX_RECENT);
        for f in self.favourites.iter_mut().filter(|s| s.address == a) {
            f.fingerprint = Some(fingerprint);
            f.last_used = now;
            if !name.is_empty() {
                f.name = clean_name(name);
            }
        }
        Ok(())
    }

    /// Mark or unmark `address` a favourite.
    pub fn set_favourite(&mut self, address: &str, name: &str, favourite: bool) -> io::Result<()> {
        let a = canonical_address(address)?;
        let present = self.favourites.iter().any(|s| s.address == a);
        if favourite && !present && self.favourites.len() < MAX_FAVOURITES {
            let known = self.recent.iter().find(|s| s.address == a);
            self.favourites.push(Saved {
                address: a.clone(),
                name: clean_name(name),
                fingerprint: known.and_then(|s| s.fingerprint),
                last_used: known.map_or(0, |s| s.last_used),
            });
        } else if !favourite {
            self.favourites.retain(|s| s.address != a);
        }
        Ok(())
    }
}

/// Connect to the server a player typed, its certificate pinned when the
/// book knows its fingerprint; on success the book records it as used
/// with the certificate's fingerprint (pinned on first use). Saving the
/// book is the caller's.
pub fn connect_direct(
    address: &str,
    book: &mut ServerBook,
    options: TransportOptions,
) -> io::Result<Client> {
    let addr = parse_address(address)?;
    let pinned = book.fingerprint(address);
    let client = Client::connect(addr, pinned, options)?;
    let name = book
        .favourites
        .iter()
        .chain(&book.recent)
        .find(|s| Some(&s.address) == canonical_address(address).ok().as_ref())
        .map(|s| s.name.clone())
        .unwrap_or_default();
    book.used(address, &name, client.server_fingerprint())?;
    Ok(client)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::identity::ServerCert;
    use crate::transport::Server;

    #[test]
    fn addresses_are_read_as_typed_with_the_game_port_by_default() {
        let c = |s: &str| canonical_address(s).unwrap();
        assert_eq!(c("192.168.7.224"), "192.168.7.224:47100");
        assert_eq!(c(" 192.168.7.224:47101 "), "192.168.7.224:47101");
        assert_eq!(c("fe80::1"), "[fe80::1]:47100");
        assert_eq!(c("[fe80::1]"), "[fe80::1]:47100");
        assert_eq!(c("[::1]:5000"), "[::1]:5000");
        assert_eq!(c("Mercs-Host.lan"), "mercs-host.lan:47100");
        assert_eq!(c("mercs-host:9"), "mercs-host:9");
        for bad in [
            "",
            "a b",
            "host:",
            "host:99999",
            "host:0",
            "[fe80::1",
            "ho/st",
        ] {
            assert!(canonical_address(bad).is_err(), "{bad:?}");
        }
        assert_eq!(
            parse_address("127.0.0.1").unwrap(),
            "127.0.0.1:47100".parse().unwrap()
        );
        assert!(parse_address("localhost:5").unwrap().ip().is_loopback());
    }

    #[test]
    fn the_book_keeps_recent_and_favourites_across_a_save() {
        let dir = std::env::temp_dir().join(format!("mercs-net-book-{}", std::process::id()));
        let path = dir.join("servers.txt");
        let mut b = ServerBook::load(&path).unwrap();
        assert_eq!(b, ServerBook::default(), "no file is an empty book");
        for i in 0..25u8 {
            b.used(&format!("10.0.0.{i}"), &format!("Server\t{i}\n"), [i; 32])
                .unwrap();
        }
        assert_eq!(b.recent.len(), MAX_RECENT);
        assert_eq!(b.recent[0].address, "10.0.0.24:47100", "most recent first");
        assert_eq!(b.recent[0].name, "Server 24");
        b.set_favourite("10.0.0.20", "Friday", true).unwrap();
        b.set_favourite("192.168.7.224:47100", "R2", true).unwrap();
        b.used("10.0.0.20", "", [99; 32]).unwrap();
        assert_eq!(b.fingerprint("10.0.0.20:47100"), Some([99; 32]));
        assert_eq!(
            b.favourites[0].name, "Friday",
            "an empty name keeps the old"
        );
        assert_eq!(b.fingerprint("192.168.7.224"), None);
        b.pin("192.168.7.224", [5; 32]).unwrap();
        b.save(&path).unwrap();
        let back = ServerBook::load(&path).unwrap();
        assert_eq!(back, b);
        b.set_favourite("10.0.0.20", "", false).unwrap();
        assert_eq!(b.favourites.len(), 1);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_direct_connect_pins_the_certificate_on_first_use_and_refuses_another() {
        let cert = ServerCert::generate().unwrap();
        let s = Server::bind("127.0.0.1:0".parse().unwrap(), &cert, Default::default()).unwrap();
        let address = s.local_addr().to_string();
        let mut book = ServerBook::default();
        let c = connect_direct(&address, &mut book, Default::default()).unwrap();
        assert_eq!(c.server_fingerprint(), cert.fingerprint());
        assert_eq!(book.fingerprint(&address), Some(cert.fingerprint()));
        drop(c);
        // Pinned now: the same server is accepted...
        let c = connect_direct(&address, &mut book, Default::default()).unwrap();
        drop(c);
        // ...and one presenting another certificate is not.
        book.pin(&address, [1; 32]).unwrap();
        let e = connect_direct(&address, &mut book, Default::default())
            .err()
            .expect("another certificate refused");
        assert!(crate::transport::certificate_refused(&e), "{e}");
        assert_eq!(book.fingerprint(&address), Some([1; 32]), "unchanged");
        book.forget_fingerprint(&address).unwrap();
        assert!(connect_direct(&address, &mut book, Default::default()).is_ok());
    }
}
