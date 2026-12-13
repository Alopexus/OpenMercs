//! Ordered text and verbatim offline notices shared by both About views.
pub const STATUS: &str = "The OpenMercs engine source code is licensed under the GNU General Public License, version 3 only (GPLv3). You may modify and redistribute it under those terms. It comes without warranty to the extent permitted by law.";
pub const SCOPE: &str = "This licence excludes game media, music and third-party works.";
pub const VIEW_GPL: &str = "View GPLv3";
pub const WEBSITE: &str = "https://alopex.com.au";
pub const ENGINE: &str = "Independent engine for use with your own copy of MechWarrior 2: Mercenaries. Original game files and CD music are not included.";
pub const TEAM: &str = "Original MechWarrior 2: Mercenaries development team";
pub const NAMES: [&str; 17] = [
    "Jack Mamais",
    "Matt Candler",
    "Dustin Browder",
    "Bill Ferrer",
    "Mason Deming",
    "Jerrett Farmer",
    "John Keating",
    "Daiva Venckus",
    "Tim Morten",
    "Ken Hullett",
    "John Peck",
    "Henry Yu",
    "Smith Surasmith",
    "Sean Kinnear",
    "Jody Franzen",
    "Dan Kegel",
    "Jeehun Hwang",
];
pub const CREDITS: [&str; 3] = [
    "Created and Directed by Rhys Jones (Alopex) - https://alopex.com.au",
    "Soundtrack produced by Alopex based on original compositions by Jeehun Hwang",
    "Remade sound library by Kh0rnz, provided for OpenMercs.",
];
pub const RIGHTS: &str = "Based on MechWarrior 2: Mercenaries © Activision / FASA. Not affiliated with or endorsed by its rights holders. Requires the player's own copy of the game.";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum License {
    Engine,
    ThirdParty(usize),
}

impl License {
    pub fn text(self) -> (&'static str, &'static str) {
        match self {
            Self::Engine => ("GPL-3.0-only", include_str!("../../../COPYING")),
            Self::ThirdParty(i) => LICENSES[i],
        }
    }
}

pub const LICENSES: &[(&str, &str)] = &[
    (
        "Barlow",
        include_str!("../../mercs-client/fonts/OFL-barlow.txt"),
    ),
    (
        "Barlow Condensed",
        include_str!("../../mercs-client/fonts/OFL-barlowcondensed.txt"),
    ),
    (
        "IBM Plex Mono",
        include_str!("../../mercs-client/fonts/OFL-ibmplexmono.txt"),
    ),
    (
        "libsmacker",
        include_str!("../../../third_party/libsmacker/COPYING"),
    ),
    (
        "libopus",
        include_str!("../../../third_party/libopus/COPYING"),
    ),
    (
        "FidelityFX FSR",
        include_str!("../../../third_party/fidelityfx-fsr/LICENSE.txt"),
    ),
    (
        "SMAA",
        include_str!("../../../third_party/smaa/LICENSE.txt"),
    ),
    (
        "winit",
        include_str!("../../../third_party/winit-0.30.13/LICENSE"),
    ),
];

#[test]
fn about_notices_are_complete_and_distinct() {
    assert_eq!(LICENSES.len(), 8);
    for (i, (name, body)) in LICENSES.iter().enumerate() {
        assert!(!body.trim().is_empty());
        assert!(!LICENSES[..i].iter().any(|(previous, _)| previous == name));
    }
    for (i, name) in NAMES.iter().enumerate() {
        assert!(!NAMES[..i].contains(name));
    }
    assert_eq!(NAMES.len(), 17);
    assert_eq!(
        CREDITS,
        [
            "Created and Directed by Rhys Jones (Alopex) - https://alopex.com.au",
            "Soundtrack produced by Alopex based on original compositions by Jeehun Hwang",
            "Remade sound library by Kh0rnz, provided for OpenMercs.",
        ]
    );
    assert!(CREDITS[0].ends_with(WEBSITE));
    assert_eq!(
        STATUS,
        "The OpenMercs engine source code is licensed under the GNU General Public License, version 3 only (GPLv3). You may modify and redistribute it under those terms. It comes without warranty to the extent permitted by law."
    );
    let (id, body) = License::Engine.text();
    assert_eq!(id, "GPL-3.0-only");
    assert_eq!(body.len(), 35147);
    assert!(body.contains("Version 3, 29 June 2007"));
    assert!(body.contains("END OF TERMS AND CONDITIONS"));
    assert!(
        body.trim_end()
            .ends_with("<http://www.gnu.org/philosophy/why-not-lgpl.html>.")
    );
    assert!(!LICENSES.iter().any(|(_, text)| *text == body));
}
