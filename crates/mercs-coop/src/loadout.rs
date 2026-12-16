//! Local, career-independent designs for the two roster pickers.
//! A file contains a stock reference and validated MechLab changes.
//! It never supplies an executable, a career record or authority to change a seat.
use crate::edits;
use mercs_campaign::{
    career::{Launch, Mech, Mode},
    catalog,
    coop::LabEdit,
    lab,
    progression::ResourceSource,
};
use mercs_net::{
    coop::{CoopRequest, MAX_EDITS},
    identity::sha256,
};
use mercs_sim::group_keys::WEAPON_GROUPS;
use std::{
    fs,
    io::{Read, Write},
    path::Path,
};

const MAGIC: &[u8; 8] = b"OMDES01\n";
const MAX_BYTES: usize = 16 * 1024;

#[derive(Clone, Debug)]
pub struct Draft {
    stock: Mech,
    working: lab::WorkingCopy,
    changes: Vec<LabEdit>,
    pub modes: [bool; WEAPON_GROUPS],
}

fn stock_hash(stock: &Mech) -> [u8; 32] {
    sha256(&mercs_campaign::save::encode_coop_mech(stock, &[]).0)
}

/// Match every word, in any order, against a chassis, variant or saved name.
#[must_use]
pub fn matches(query: &str, chassis: &str, variant: &str, title: &str) -> bool {
    let row = format!("{chassis} {variant} {title}").to_lowercase();
    query
        .split_whitespace()
        .all(|word| row.contains(&word.to_lowercase()))
}

impl Draft {
    pub fn new(source: &impl ResourceSource, variant: &str) -> Result<Self, String> {
        if variant.len() != 8 || !variant.is_ascii() {
            return Err("Invalid variant code.".into());
        }
        let designation = variant.to_ascii_lowercase();
        let row = catalog::chassis_by_key(&designation[..3]).ok_or("Unknown chassis.")?;
        let config = source
            .mek(&designation)
            .ok_or("This variant or its add-on is unavailable.")?;
        if row.tonnage != config.tonnage || config.pieces.len() != 8 {
            return Err("Chassis and configuration disagree.".into());
        }
        let stock = Mech {
            identity: None,
            assigned_crew: None,
            chassis_key: row.key.into(),
            designation,
            technology_base: row.technology_base,
            era_year: 0,
            pending_change: false,
            lab_committed: false,
            repair_levels: None,
            repair_config: None,
            group_fire: Default::default(),
            config,
        };
        let working = lab::WorkingCopy::new(&stock, &[], Mode::Mercenary);
        Ok(Self {
            stock,
            working,
            changes: vec![],
            modes: [false; WEAPON_GROUPS],
        })
    }

    #[must_use]
    pub fn preview(&self) -> &lab::WorkingCopy {
        &self.working
    }

    pub fn edit(&mut self, edit: LabEdit) -> Result<(), String> {
        if self.changes.len() >= MAX_EDITS {
            return Err("Design edit limit reached.".into());
        }
        edit.apply(&mut self.working).map_err(|e| e.detail())?;
        self.changes.push(edit);
        Ok(())
    }

    /// Group numbers in the file and editor are one-based. Keep all unrelated
    /// metadata and identify entries by their code even after a reorder.
    pub fn assign(&mut self, code: u32, group: u8) -> Result<(), String> {
        if !(1..=WEAPON_GROUPS).contains(&usize::from(group)) {
            return Err("Choose a group between 1 and 5.".into());
        }
        let weapon = self
            .working
            .mech
            .config
            .weapons
            .iter_mut()
            .find(|w| w.equipment_code == code)
            .ok_or("This entry is no longer installed.")?;
        // Some stock entries encode the first group with the default
        // selector (0xf). Keep that byte when reading an unchanged group.
        if weapon.constructor_selector() != u32::from(group - 1) {
            weapon.mount_metadata = (weapon.mount_metadata & !0xf00) | (u32::from(group - 1) << 8);
        }
        Ok(())
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.working.distribution.is_some() {
            return Err("Finish the refit first.".into());
        }
        let m = &self.working.mech;
        if lab::remaining_tonnage(&m.config, m.technology_base) < 0 {
            return Err("Design exceeds the chassis tonnage.".into());
        }
        Ok(())
    }

    /// Apply to one unowned Instant Action slot, preserving the launch's
    /// identity, other seats and mission. Return the preferences separately.
    pub fn apply_to(
        &self,
        launch: &mut Launch,
        index: usize,
    ) -> Result<[bool; WEAPON_GROUPS], String> {
        self.validate()?;
        if launch.generated.is_none() || launch.player.mech.identity.is_some() {
            return Err("Choose an Instant Action roster.".into());
        }
        let seat = std::iter::once(&mut launch.player)
            .chain(launch.lance.iter_mut())
            .nth(index)
            .ok_or("No such roster slot.")?;
        if seat.mech.identity.is_some()
            || seat.mech.designation != self.stock.designation
            || seat.mech.config != self.stock.config
        {
            return Err("The selected slot has changed.".into());
        }
        seat.mech.config.clone_from(&self.working.mech.config);
        if index == 0 {
            mercs_session::launch::player_modes(launch, self.modes);
        }
        Ok(self.modes)
    }

    pub fn apply_enemy(
        &self,
        launch: &mut Launch,
        index: usize,
        expected: &str,
    ) -> Result<(), String> {
        self.validate()?;
        if launch.scene != mercs_campaign::instant_action::SCENE
            || launch.player.mech.identity.is_some()
            || !expected.eq_ignore_ascii_case(&self.stock.designation)
        {
            return Err("The selected enemy slot has changed.".into());
        }
        mercs_session::launch::enemy_design(launch, index, &self.working.mech)
    }

    /// Never silently substitute the base variant for a customised design.
    /// Match the host's actual configuration before accepting its seat.
    pub fn matches_seat(&self, offered: &Mech) -> bool {
        self.validate().is_ok()
            && self
                .stock
                .designation
                .eq_ignore_ascii_case(&offered.designation)
            && self.working.mech.config == offered.config
    }

    fn encode(&self, title: &str) -> Result<Vec<u8>, String> {
        self.validate()?;
        if title.trim().is_empty() || title.len() > 96 || title.chars().any(char::is_control) {
            return Err("Choose a non-empty name of at most 96 bytes.".into());
        }
        let mut data = MAGIC.to_vec();
        data.extend(self.stock.designation.as_bytes());
        data.extend(stock_hash(&self.stock));
        data.push(u8::try_from(title.len()).unwrap());
        data.extend(title.as_bytes());
        data.extend(self.modes.map(u8::from));
        let rows = &self.working.mech.config.weapons;
        data.push(u8::try_from(rows.len()).map_err(|_| "Too many entries.")?);
        for row in rows {
            data.extend(row.equipment_code.to_le_bytes());
            data.push(u8::try_from(row.constructor_selector() + 1).unwrap());
        }
        data.extend(
            CoopRequest::Refit {
                edits: self.changes.iter().copied().map(edits::to_wire).collect(),
            }
            .encode(),
        );
        data.extend(sha256(&data));
        if data.len() > MAX_BYTES {
            return Err("Design is too large.".into());
        }
        Ok(data)
    }

    /// Save as a new file by default. An explicit confirmed replacement
    /// writes a complete sibling first so a failed edit keeps the old file.
    pub fn save(&self, path: &Path, title: &str, overwrite: bool) -> Result<(), String> {
        let bytes = self.encode(title)?;
        let tmp = path.with_extension(format!("{}.pending", std::process::id()));
        let mut file = fs::File::create_new(&tmp).map_err(|e| e.to_string())?;
        let result = (|| {
            file.write_all(&bytes)?;
            file.sync_all()?;
            drop(file);
            if overwrite {
                fs::rename(&tmp, path)
            } else {
                fs::hard_link(&tmp, path)
            }
        })();
        let _ = fs::remove_file(tmp);
        result.map_err(|e| e.to_string())
    }

    pub fn load(source: &impl ResourceSource, path: &Path) -> Result<(String, Self), String> {
        let mut bytes = Vec::new();
        fs::File::open(path)
            .and_then(|f| f.take(MAX_BYTES as u64 + 1).read_to_end(&mut bytes))
            .map_err(|e| e.to_string())?;
        Self::decode(source, &bytes)
    }

    fn decode(source: &impl ResourceSource, bytes: &[u8]) -> Result<(String, Self), String> {
        const INVALID: &str = "Invalid or damaged design.";
        if bytes.len() > MAX_BYTES || bytes.len() < 32 {
            return Err(INVALID.into());
        }
        let (body, digest) = bytes.split_at(bytes.len() - 32);
        if sha256(body) != digest {
            return Err(INVALID.into());
        }
        let mut input = body
            .strip_prefix(MAGIC)
            .ok_or("Unsupported design version.")?;
        let mut take = |n| {
            let (head, tail) = input.split_at_checked(n).ok_or(INVALID)?;
            input = tail;
            Ok::<_, &str>(head)
        };
        let variant = std::str::from_utf8(take(8)?).map_err(|_| INVALID)?;
        let mut draft = Self::new(source, variant)?;
        if take(32)? != stock_hash(&draft.stock) {
            return Err("The base variant has changed.".into());
        }
        let len = usize::from(take(1)?[0]);
        let title = std::str::from_utf8(take(len)?)
            .map_err(|_| INVALID)?
            .to_string();
        for value in &mut draft.modes {
            *value = match take(1)?[0] {
                0 => false,
                1 => true,
                _ => return Err(INVALID.into()),
            };
        }
        let count = usize::from(take(1)?[0]);
        let groups = take(5 * count)?;
        let CoopRequest::Refit { edits } = CoopRequest::decode(input).map_err(|_| INVALID)? else {
            return Err(INVALID.into());
        };
        for edit in edits::all_from_wire(&edits).ok_or(INVALID)? {
            draft.edit(edit)?;
        }
        for row in groups.chunks_exact(5) {
            draft.assign(u32::from_le_bytes(row[..4].try_into().unwrap()), row[4])?;
        }
        if draft.encode(&title)? != bytes {
            return Err(INVALID.into());
        }
        Ok((title, draft))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn search_matches_split_names_and_codes() {
        assert!(matches("WOLF tbr", "Timber Wolf", "TBR00STD", ""));
        assert!(matches("blue", "Timber Wolf", "TBR00STD", "Blue Bay"));
        assert!(!matches("blue", "Timber Wolf", "TBR00STD", ""));
    }

    #[test]
    #[ignore = "needs MERCS_PRJ"]
    fn custom_xl_reopens_with_equipment_and_groups_intact() {
        let archive =
            mercs_shell::Archive::open(fs::read(std::env::var_os("MERCS_PRJ").unwrap()).unwrap())
                .unwrap();
        for variant in ["cmd00std", "tbr00std"] {
            let mut draft = Draft::new(&archive, variant).unwrap();
            if lab::has_alternate_engine(&draft.preview().mech.config) {
                draft
                    .edit(LabEdit::AlternateEngine { alternate: false })
                    .unwrap();
            }
            let code = draft.preview().mech.config.weapons[0].equipment_code;
            draft.assign(code, 5).unwrap();
            draft.modes[4] = true;
            let standard = draft.preview().mech.config.clone();
            draft
                .edit(LabEdit::AlternateEngine { alternate: true })
                .unwrap();
            let path =
                std::env::temp_dir().join(format!("xl-{variant}-{}.omd", std::process::id()));
            draft.save(&path, "XL", true).unwrap();
            let (_, mut restored) = Draft::load(&archive, &path).unwrap();
            fs::remove_file(path).unwrap();
            assert_eq!(restored.preview(), draft.preview());
            assert_eq!(restored.modes, draft.modes);
            restored
                .edit(LabEdit::AlternateEngine { alternate: false })
                .unwrap();
            assert_eq!(restored.preview().mech.config, standard);
        }
    }

    #[test]
    #[ignore = "needs the original MERCS_PRJ"]
    fn saved_designs_reach_only_their_ia_slots_after_launch_round_trip() {
        use mercs_campaign::{
            instant_action::{self, EnemyPick, EnemySkill, Setup},
            ruleset::Ruleset,
            save,
        };
        let p = std::path::PathBuf::from(std::env::var_os("MERCS_PRJ").unwrap());
        let source = mercs_shell::Archive::open(fs::read(&p).unwrap())
            .unwrap()
            .with_random_catalog(&fs::read(p.with_file_name("MW2SHELL.DLL")).unwrap())
            .unwrap();
        let setup = Setup {
            player: vec!["tbr00std".into(), "cmd00std".into()],
            enemy: vec![
                EnemyPick::Mech("cmd00std".into()),
                EnemyPick::Mech("cmd00std".into()),
            ],
            mission: 0,
            difficulty: 1,
            planet: None,
            seed: 5,
        };
        let mut launch =
            instant_action::build(&setup, EnemySkill::Page, &source, Ruleset::ENHANCED)
                .unwrap()
                .launch;
        let mut player = Draft::new(&source, "tbr00std").unwrap();
        player.modes[3] = true;
        player.apply_to(&mut launch, 0).unwrap();
        let mut enemy = Draft::new(&source, "cmd00std").unwrap();
        let code = enemy.preview().mech.config.weapons[0].equipment_code;
        enemy.assign(code, 5).unwrap();
        enemy.apply_enemy(&mut launch, 1, "cmd00std").unwrap();
        let restored = save::decode_launch(&save::encode_launch(&launch)).unwrap();
        let rules = mercs_session::rules::FlightRules::of(restored.ruleset);
        let built = mercs_session::assembly::assemble(
            source.bytes(),
            &[],
            None,
            Some(&restored),
            &rules,
            mercs_session::world_repair::options(&rules),
        )
        .unwrap();
        assert_eq!(
            built.session.runtime.pilots[0].group_fire_by_group,
            player.modes
        );
        let mut matched = [false; 2];
        for a in &built.session.runtime.ai {
            let label = &built.report.actor_labels[a.actor_index];
            if let Some(i) = ["Enemy 1", "Enemy 2"].iter().position(|name| label == name) {
                matched[i] = true;
                assert_eq!(a.mech.slots[0].mount.group == 4, i == 1);
            }
        }
        assert_eq!(matched, [true, true]);
    }

    #[test]
    #[ignore = "needs original MERCS_PRJ and its catalogue"]
    fn design_round_trip_is_isolated_and_requires_the_correct_seat() {
        use mercs_campaign::{
            instant_action::{self, EnemyPick, EnemySkill, Setup},
            ruleset::Ruleset,
        };
        let p = std::path::PathBuf::from(std::env::var_os("MERCS_PRJ").unwrap());
        let archive = mercs_shell::Archive::open(fs::read(&p).unwrap())
            .unwrap()
            .with_random_catalog(&fs::read(p.with_file_name("MW2SHELL.DLL")).unwrap())
            .unwrap();
        let setup = Setup {
            player: vec!["tbr00std".into(), "cmd00std".into()],
            enemy: vec![EnemyPick::Random],
            mission: 0,
            difficulty: 0,
            planet: None,
            seed: 5,
        };
        let mut launch =
            instant_action::build(&setup, EnemySkill::Page, &archive, Ruleset::ENHANCED)
                .unwrap()
                .launch;
        let initial = launch.clone();
        let mut draft = Draft::new(&archive, "tbr00std").unwrap();
        let code = draft.preview().mech.config.weapons[0].equipment_code;
        assert!(draft.assign(code, 6).is_err());
        draft
            .edit(LabEdit::Armour {
                section: 1,
                side: lab::ArmourSide::Front,
                delta: -1,
            })
            .unwrap();
        draft.assign(code, 5).unwrap();
        draft.modes[4] = true;
        let file = std::env::temp_dir().join(format!("om-draft-{}.omd", std::process::id()));
        draft.save(&file, "Test", false).unwrap();
        assert!(draft.save(&file, "Duplicate", false).is_err());
        let (name, loaded) = Draft::load(&archive, &file).unwrap();
        assert_eq!(name, "Test");
        assert_eq!(draft.preview(), loaded.preview());
        assert!(!loaded.matches_seat(&launch.player.mech));
        assert!(loaded.apply_to(&mut launch, 1).is_err());
        assert_eq!(launch, initial);
        assert!(loaded.apply_to(&mut launch, 0).unwrap()[4]);
        assert!(loaded.matches_seat(&launch.player.mech));
        assert_eq!(launch.lance, initial.lance);
        assert_eq!(
            launch.player.mech.config.weapons[0].constructor_selector(),
            4
        );
        assert_eq!(archive.mek("tbr00std").unwrap(), initial.player.mech.config);
        let mut bytes = fs::read(&file).unwrap();
        bytes[0] ^= 1;
        assert!(Draft::decode(&archive, &bytes).is_err());
        fs::remove_file(file).unwrap();
    }
}
