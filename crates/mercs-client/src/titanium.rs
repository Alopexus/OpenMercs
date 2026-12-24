//! Verified against both the Titanium 16-bit disc tree and its installed files.
use super::crc32::crc32;
pub const HELP: &str = "Use original Mercenaries Titanium files. MechVM, other Quadrilogy versions or a damaged copy can change these files.";
const QUADRILOGY_SHA256: &str = "71bd4593014ba317b88ec17bbd13fe86fca3ca0eab9833dc32b55157c0dd4b4a";

pub fn quadrilogy(name: &str, bytes: &[u8]) -> bool {
    name.eq_ignore_ascii_case("MW2SHELL.DLL")
        && bytes.len() == 881_152
        && crc32(bytes) == 0x7F4C_A200
        && mercs_net::identity::hex(&mercs_net::identity::sha256(bytes))
            .eq_ignore_ascii_case(QUADRILOGY_SHA256)
}
/// The archive's length, by which a disc's copies are told apart unread.
#[allow(dead_code)] // the launcher's
pub const ARCHIVE_BYTES: u64 = 51_841_737;
/// The folders the original's installers use, under a drive's root.
pub const INSTALL_FOLDERS: [&str; 5] = [
    r"Program Files\Activision\Mercenaries Titanium",
    r"Program Files (x86)\Activision\Mercenaries Titanium",
    r"Activision\Mercenaries Titanium",
    r"Games\Mercenaries Titanium",
    "MERCS",
];
pub const FILES: &[(&str, u64, u32, &str)] = &[
    (
        "DATABASE.MW2",
        16359005,
        0x3328_E6CC,
        "6f04fc958c88e6bdfefea9a43ff8624b6eeb99fdd8454a943b7d0234ffd7435e",
    ),
    (
        "MW2.PRJ",
        51841737,
        0xE975_F27A,
        "1f4410c0b80f5ab62bff64f1919b44e9123d8822365c4e77fd0d10a7fa178985",
    ),
    (
        "MW2SHELL.DLL",
        881152,
        0x62A1_670E,
        "3216b2f1ffd752796cbdce831f1de87ee4c969600fa92695dac3aadcb25828d3",
    ),
    (
        "SKYGND.PAR",
        21518,
        0x3551_9BB0,
        "d5be35e065dd70d755661573fd8c351fb3912d39b5caa0dfde7bff032e71a9f1",
    ),
    (
        "Missions/BAS1.MWM",
        52224,
        0xB4B8_07F1,
        "c42eeeb8b7c885362cb6e9b83bc88caf158d466b12d4ff550a883466c288da5f",
    ),
    (
        "Missions/BAS2.MWM",
        47104,
        0x35DE_F64C,
        "11610ba313415948f51b830a5edcf8ccf1f63f59af9887b03529170edf0db160",
    ),
    (
        "Missions/BAS3.MWM",
        45568,
        0xA191_31B1,
        "2cbbc701c35bf4d39b802e31e8814d3b410c570f41c774020c541d575322a8d5",
    ),
    (
        "Missions/BAS4.MWM",
        50176,
        0x1EF3_9E89,
        "cb2bd470cb7c249d9047222d020d4ae44a4386d0324b251cbb7d7283dd7760a9",
    ),
    (
        "Missions/FAL1.MWM",
        56320,
        0x8426_EA92,
        "d654a30fa785734189791fa9571b093a81e360117933ae39183f2fbcce90a9e2",
    ),
    (
        "Missions/FRE1.MWM",
        57856,
        0xDFF0_908B,
        "79f5a7958d7a3c05c51bf9a6ea848a01e731f9fe5584cba276e4a54ecba3e8b6",
    ),
    (
        "Missions/FRE2.MWM",
        56320,
        0x1D32_D3BE,
        "e960cc073df59522472e5bf77a1659cf662187a8351fa174a511bd8ab0c25da7",
    ),
    (
        "Missions/FRE3.MWM",
        62464,
        0x4D7F_209B,
        "7ef257fd97fa53fd3413e9de0c85262adab0396e4f9b463bda4bd796fcbd37ab",
    ),
    (
        "Missions/FRE5.MWM",
        54784,
        0x8B54_7B59,
        "53da0d697a14f9dc36c3b9836877bb9a59a2604133f1575046b16434db69ed82",
    ),
    (
        "Missions/FRE7.MWM",
        45568,
        0x72B9_5B38,
        "7529e42eea57ebab73067f0e00c3705db133e382cc81d6a5c5fb35a67225047d",
    ),
    (
        "Missions/FRE8.MWM",
        46080,
        0xE147_F539,
        "4ee313b85d7c7a4aa19aab6a949a0866190c62ca82ad7fe11b3f8442eb69043e",
    ),
    (
        "Missions/FREA.MWM",
        55808,
        0xF5F7_4277,
        "ea6a3db4254ad89e9aec46c5c9c39c225b75e326248a4dc065418ef86084ef98",
    ),
    (
        "Missions/FREB.MWM",
        56832,
        0x8A93_EF4E,
        "7a32b3daf84cc711e9b50d5f5f7d1afadce4e13ba01c3d60feb70f6fc2c15f23",
    ),
];

pub fn mismatch(name: &str, bytes: &[u8]) -> Option<String> {
    if quadrilogy(name, bytes) {
        return None;
    }
    let &(_, len, crc, sha) = FILES.iter().find(|row| row.0.eq_ignore_ascii_case(name))?;
    let actual = crc32(bytes);
    if len != bytes.len() as u64 || crc != actual {
        return Some(format!(
            "Expected CRC-32 {crc:08X} ({len} bytes), got {actual:08X} ({} bytes).",
            bytes.len()
        ));
    }
    let digest = mercs_net::identity::hex(&mercs_net::identity::sha256(bytes));
    (!sha.eq_ignore_ascii_case(&digest))
        .then(|| format!("SHA-256 mismatch. Expected {sha}, got {digest}."))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "needs MERCS_QUADRILOGY_SHELL"]
    fn quadrilogy_is_only_an_exception_for_the_verified_catalogue() {
        let mut bytes = std::fs::read(std::env::var_os("MERCS_QUADRILOGY_SHELL").unwrap()).unwrap();
        assert!(quadrilogy("mw2shell.dll", &bytes));
        assert!(mismatch("MW2SHELL.DLL", &bytes).is_none());
        assert!(mismatch("DATABASE.MW2", &bytes).is_some());
        bytes[100] ^= 1;
        assert!(mismatch("MW2SHELL.DLL", &bytes).is_some());
    }
    #[test]
    fn titanium_integrity_is_per_file() {
        assert_eq!(crc32(b"123456789"), 0xcbf4_3926);
        for &(name, _, _, _) in FILES {
            assert!(mismatch(name, b"wrong").is_some(), "{name}");
        }
        assert!(mismatch("Missions/Custom.MWM", b"custom").is_none());
    }
}
