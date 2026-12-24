//! **The credits roll's words and their order.** The names are kept here and
//! nowhere else; the original's team, the soundtrack's line and the rights
//! notice are About's own ([`crate::about`]). The roll itself is the
//! client's, and when it plays is `shell/cinematics.rs`.
use crate::about;

pub const DIRECTED: &str = "Created and Directed by Rhys Jones (Alopex)";
pub const SOUND_LIBRARY: &str = "Remade sound library by Kh0rnz - Shrike0555";
pub const TESTERS: &str = "Testers";
pub const COMMUNITY: &str = "The OpenMercs Discord community";

/// The testers set larger, first.
pub const LEAD_TESTERS: [&str; 3] = ["Jerad2142", "Mechwarrior414712", "Matt Nawrocki"];

/// The others, each as he spells it.
pub const MORE_TESTERS: [&str; 25] = [
    "ArmoredBeercan",
    "burnup",
    "Darxio",
    "DEADMEAT2463",
    "DeathlyEyes",
    "El Jefe",
    "EnderHero00",
    "Gregory Able",
    "grinny",
    "Gubblemaster69",
    "gudicon",
    "hellojpg",
    "Igor The Bylarge",
    "James_Chem",
    "Johnyboy420",
    "LynnBeck",
    "N i C K'",
    "Number 9",
    "Reanimate",
    "Silas Aurelius",
    "theoden_of_rohan",
    "TrunksMaxamillan",
    "TwoShu",
    "WampaStompa",
    "Will9761",
];

/// The two closing lines, each on its own.
pub const THANKS: &str = "Thank you to everyone in the OpenMercs Discord community for your positivity, excitement and support for the project.";
pub const LAST_THANKS: &str = "Special thanks to my loving wife, Pooja.";

/// One entry of the roll, top to bottom.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Entry {
    /// The OpenMercs wordmark.
    Wordmark,
    /// Who made it.
    Lead(&'static str),
    /// A line of credit.
    Line(&'static str),
    /// A new section's heading.
    Heading(&'static str),
    /// The heading's second line.
    Under(&'static str),
    /// A name set larger.
    LeadName(&'static str),
    Name(&'static str),
    /// A closing line, on its own.
    Thanks(&'static str),
    /// The last thing read before the notice: larger, with room around it.
    LastThanks(&'static str),
    /// The rights notice, last and small.
    Rights(&'static str),
}

/// The whole roll, in order.
#[must_use]
pub fn roll() -> Vec<Entry> {
    let mut roll = vec![
        Entry::Wordmark,
        Entry::Lead(DIRECTED),
        Entry::Line(about::CREDITS[1]),
        Entry::Lead(SOUND_LIBRARY),
        Entry::Heading(TESTERS),
        Entry::Under(COMMUNITY),
    ];
    roll.extend(LEAD_TESTERS.map(Entry::LeadName));
    roll.extend(MORE_TESTERS.map(Entry::Name));
    roll.push(Entry::Heading(about::TEAM));
    roll.extend(about::NAMES.map(Entry::Name));
    roll.push(Entry::Thanks(THANKS));
    roll.push(Entry::LastThanks(LAST_THANKS));
    roll.push(Entry::Rights(about::RIGHTS));
    roll
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **The roll as it was given**, word for word and in its order: a name
    /// dropped, respelled or moved fails here.
    #[test]
    fn the_roll_reads_as_it_was_given() {
        let expected = "\
[wordmark]
Created and Directed by Rhys Jones (Alopex)
Soundtrack produced by Alopex based on original compositions by Jeehun Hwang
Remade sound library by Kh0rnz - Shrike0555
# Testers
The OpenMercs Discord community
* Jerad2142
* Mechwarrior414712
* Matt Nawrocki
ArmoredBeercan
burnup
Darxio
DEADMEAT2463
DeathlyEyes
El Jefe
EnderHero00
Gregory Able
grinny
Gubblemaster69
gudicon
hellojpg
Igor The Bylarge
James_Chem
Johnyboy420
LynnBeck
N i C K'
Number 9
Reanimate
Silas Aurelius
theoden_of_rohan
TrunksMaxamillan
TwoShu
WampaStompa
Will9761
# Original MechWarrior 2: Mercenaries development team
Jack Mamais
Matt Candler
Dustin Browder
Bill Ferrer
Mason Deming
Jerrett Farmer
John Keating
Daiva Venckus
Tim Morten
Ken Hullett
John Peck
Henry Yu
Smith Surasmith
Sean Kinnear
Jody Franzen
Dan Kegel
Jeehun Hwang
Thank you to everyone in the OpenMercs Discord community for your positivity, excitement and support for the project.
** Special thanks to my loving wife, Pooja.";
        let mut lines: Vec<String> = roll()
            .iter()
            .map(|entry| match entry {
                Entry::Wordmark => "[wordmark]".to_owned(),
                Entry::Heading(text) => format!("# {text}"),
                Entry::LeadName(text) => format!("* {text}"),
                Entry::LastThanks(text) => format!("** {text}"),
                Entry::Lead(text)
                | Entry::Line(text)
                | Entry::Under(text)
                | Entry::Name(text)
                | Entry::Thanks(text)
                | Entry::Rights(text) => (*text).to_owned(),
            })
            .collect();
        assert_eq!(
            lines.pop().as_deref(),
            Some(about::RIGHTS),
            "the notice last"
        );
        assert_eq!(lines.join("\n"), expected);
        assert!(
            about::CREDITS[0].starts_with(DIRECTED),
            "About says the same of who made it"
        );
    }
}
