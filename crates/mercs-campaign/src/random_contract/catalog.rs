//! Runtime-only presentation/catalog data from the supported original shell.
//! Addresses and consumers: docs/behavior/campaign-random-contracts.md.
use mercs_formats::pe;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Catalog {
    pub environments: Vec<String>,
    pub planets: Vec<String>,
    /// Each displayed planet's word beside its name (`0x100B5AA4`, stride
    /// 8): the owner faction (low half) and the environment index (high
    /// half), which a named planet takes instead of the draws (`0x10050F32`;
    /// only Instant Action names one).
    pub planet_homes: Vec<(usize, usize)>,
    pub factions: Vec<(String, String, String)>,
    pub pilots: Vec<String>,
    pub chassis: Vec<Vec<(String, String)>>,
    /// The two debrief texts the generator writes for a random contract
    /// (`ranNdbfs`, `ranNdbff`), in the `ORDR` markup: the success string,
    /// with one `%s` for the success award, and the failure string. See
    /// [`crate::debrief::random_text`].
    pub debrief_success: String,
    pub debrief_failure: String,
}

impl Catalog {
    /// Read data, never load or execute the DLL. The fingerprint pins the exact
    /// researched image before interpreting preferred addresses.
    pub fn from_shell(bytes: &[u8]) -> Result<Self, String> {
        let hash = bytes.iter().fold(0xcbf29ce484222325_u64, |h, b| {
            (h ^ u64::from(*b)).wrapping_mul(0x100000001b3)
        });
        let (delta, success, failure) =
            layout(hash).ok_or("Random contracts need a recognised Mercenaries MW2SHELL.DLL.")?;
        let image = pe::inspect(bytes).map_err(|e| e.to_string())?;
        let read = |address: u32, size: usize| -> Result<&[u8], String> {
            let rva = address
                .checked_sub(image.image_base as u32)
                .ok_or("Invalid catalog address")?;
            for section in &image.sections {
                if let Some(delta) = rva.checked_sub(section.virtual_address)
                    && delta as usize + size <= section.raw_size as usize
                {
                    let at = section.raw_offset as usize + delta as usize;
                    return bytes.get(at..at + size).ok_or("Truncated catalog".into());
                }
            }
            Err("Catalog address is not backed by file data".into())
        };
        let string = |pointer: u32| -> Result<String, String> {
            let address = u32::from_le_bytes(read(pointer - delta, 4)?.try_into().unwrap());
            let mut text = String::new();
            for i in 0..256 {
                let b = read(address + i, 1)?[0];
                if b == 0 {
                    return Ok(text);
                }
                text.push(char::from(b));
            }
            Err("Unterminated catalog string".into())
        };
        // A string compiled in place, not behind a pointer: the generator
        // passes these two addresses to `sprintf` itself (0x1004F490).
        let literal = |address: u32| -> Result<String, String> {
            let mut bytes = Vec::new();
            for i in 0..512 {
                let b = read(address + i, 1)?[0];
                if b == 0 {
                    return Ok(crate::authored::decode(&bytes));
                }
                bytes.push(b);
            }
            Err("Unterminated catalog string".into())
        };
        let mut catalog = Self {
            environments: Vec::new(),
            planets: Vec::new(),
            planet_homes: Vec::new(),
            factions: Vec::new(),
            pilots: Vec::new(),
            chassis: Vec::new(),
            debrief_success: literal(success)?,
            debrief_failure: literal(failure)?,
        };
        for i in 0..55 {
            catalog.environments.push(string(0x100b5948 + i * 4)?);
        }
        for i in 0..15 {
            catalog.planets.push(string(0x100b5aa0 + i * 8)?);
            let word = u32::from_le_bytes(read(0x100b5aa4 + i * 8 - delta, 4)?.try_into().unwrap());
            let (owner, environment) = ((word & 0xffff) as usize, (word >> 16) as usize);
            if owner > 2 || environment >= catalog.environments.len() {
                return Err("Invalid planet entry in the random mission catalog".into());
            }
            catalog.planet_homes.push((owner, environment));
        }
        for i in 0..7 {
            // Clan card codes are zero-initialized globals. Only the first three
            // factions can employ the company, so those globals are never read.
            catalog.factions.push((
                string(0x100b5a28 + i * 14)?,
                string(0x100b5a2c + i * 14)?,
                if i < 3 {
                    string(0x100b5a32 + i * 14)?
                } else {
                    String::new()
                },
            ));
        }
        for i in 0..13 {
            catalog.pilots.push(string(0x100b5b24 + i * 8)?);
        }
        for (address, count) in [
            (0x100b5c08, 11),
            (0x100b5d68, 10),
            (0x100b5ea8, 8),
            (0x100b5fa8, 18),
        ] {
            let mut pool = Vec::new();
            for i in 0..count {
                pool.push((string(address + i * 32 + 4)?, string(address + i * 32 + 8)?));
            }
            catalog.chassis.push(pool);
        }
        Ok(catalog)
    }
}

// Data only. Relative to Titanium the pointer tables move together,
// while the two inline texts move independently (and swap order on 3Dfx).
// Stored pointers are already native to the selected image.
fn layout(hash: u64) -> Option<(u32, u32, u32)> {
    match hash {
        // Original Titanium and the verified Quadrilogy catalogue.
        0x3082f8984f7cc91e | 0x19e2328ac64d8f20 => Some((0, 0x100b7100, 0x100b7084)),
        0xa1aea47e2dc18aa2 => Some((0x3f850, 0x10076c4c, 0x10076cdc)),
        0x399a81d38d45ac6b => Some((0x13f48, 0x100a3214, 0x100a3198)),
        _ => None,
    }
}

#[test]
fn only_verified_catalogues_have_a_layout() {
    assert!(Catalog::from_shell(&[0; 512]).is_err());
    assert_eq!(layout(0xa1aea47e2dc18aa3), None);
    assert_eq!(layout(0x3082f8984f7cc91e).unwrap().0, 0);
    assert_eq!(layout(0x19e2328ac64d8f20), layout(0x3082f8984f7cc91e));
    assert_eq!(layout(0x19e2328ac64d8f21), None);
    assert!(layout(0xa1aea47e2dc18aa2).is_some());
    assert!(layout(0x399a81d38d45ac6b).is_some());
}

#[test]
#[ignore = "requires original MERCS_PRJ and MERCS_QUADRILOGY_SHELL"]
fn quadrilogy_has_the_same_full_catalogue() {
    let prj = std::path::PathBuf::from(std::env::var_os("MERCS_PRJ").unwrap());
    let original = std::fs::read(prj.with_file_name("MW2SHELL.DLL")).unwrap();
    let mut variant = std::fs::read(std::env::var_os("MERCS_QUADRILOGY_SHELL").unwrap()).unwrap();
    assert_ne!(original, variant);
    assert_eq!(
        Catalog::from_shell(&original).unwrap(),
        Catalog::from_shell(&variant).unwrap()
    );
    variant[0] ^= 1;
    assert!(Catalog::from_shell(&variant).is_err());
}
