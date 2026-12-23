//! **What a co-op player's Mechlab takes off, the host takes off too**: a
//! commander's lobby on the loopback, a player in it, and his lab made from
//! the records the lobby sent, as the client makes it (`Shell::coop_lab`).
//! Every fitted part comes off in the player's lab for the reason it would in
//! the commander's, and the refit it sends is taken by the commander's
//! career.

use std::collections::{BTreeMap, BTreeSet};
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::{Duration, Instant};

use mercs_campaign::career::{Career, DROPSHIP_CAPACITY_SLOTS, Item, ItemClass, Mech, Mode};
use mercs_campaign::coop::Allowance;
use mercs_campaign::lab;
use mercs_coop::lobby::{CoopLobby, LobbyConfig};
use mercs_coop::remote::{CoopRemote, RemoteConfig, Standing};
use mercs_net::msg::HandshakeTerms;
use mercs_net::transport::TransportOptions;
use mercs_shell::saves::SaveStore;
use mercs_shell::shell::HOLD_FULL;
use mercs_shell::{Archive, Screen, Shell, Tab};

const SCRATCH: &str = concat!(env!("CARGO_TARGET_TMPDIR"), "/coop-guest-lab");
const MINE: i32 = 1_000;
const HIS: i32 = 1_001;

/// The archive's Mech `name` in the bay.
fn mech(bytes: &[u8], identity: i32, technology_base: i32, name: &str) -> Mech {
    let config = mercs_assets::mission_runtime::authored_config(bytes, name)
        .unwrap_or_else(|| panic!("the archive has {name}"));
    Mech {
        repair_levels: None,
        repair_config: None,
        group_fire: Default::default(),
        weapon_sets: Default::default(),
        damaged_parts: Default::default(),
        identity: Some(identity),
        chassis_key: "atl".into(),
        designation: config.display_name.clone(),
        era_year: 3050,
        technology_base,
        assigned_crew: None,
        pending_change: false,
        lab_committed: false,
        config,
    }
}

/// `slots` slots of the hold in single heat sinks.
fn hold(slots: i32) -> Vec<Item> {
    let sink = Item {
        class: ItemClass::Equipment,
        catalog_index: 1,
        value: 2_000,
        installed: None,
        damaged: false,
    };
    vec![sink; usize::try_from(slots).unwrap()]
}

/// The commander's career with two Mechs, his lobby, and a player in it.
struct Table {
    shell: Shell,
    lobby: CoopLobby,
    remote: CoopRemote,
    key: [u8; 32],
    dir: std::path::PathBuf,
}

impl Table {
    fn new(name: &str, bytes: &[u8]) -> Self {
        let dir = std::path::Path::new(SCRATCH).join(format!("{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut shell = Shell::new(SaveStore::new(dir.join("saves")));
        let mut career = Career::new(
            Mode::MercenaryCommander,
            "slot",
            "Company",
            "Commander",
            90_000_000,
        );
        career.hangar = vec![
            mech(bytes, MINE, 1, "atl00std"),
            mech(bytes, HIS, 1, "atl00std"),
        ];
        let commander = career.player().and_then(|p| p.identity).unwrap();
        mercs_campaign::personnel::assign(&mut career, commander, MINE).unwrap();
        shell.career = Some(career);
        shell.screen = Screen::Bridge;
        let loopback = SocketAddr::from(([127, 0, 0, 1], 0));
        let mut lobby = CoopLobby::start(LobbyConfig {
            bind: loopback,
            match_bind: loopback,
            terms: HandshakeTerms {
                build: "test build".into(),
                prj_hash: [7; 32],
                mwm_hash: [0; 32],
                packages: Vec::new(),
            },
            password: None,
            commander: [1; 32],
            auto_admit: true,
            archive: Arc::new(Vec::new()),
            transport: TransportOptions::default(),
            log: false,
            strikes: Vec::new(),
            end_after: None,
            enemies_fall: None,
        })
        .unwrap();
        let config = RemoteConfig {
            lobby: lobby.local_addr(),
            fingerprint: Some(lobby.fingerprint()),
            name: "Guest".into(),
            identity: dir.join("guest.key"),
            prj_hash: [7; 32],
            build: "test build".into(),
            password: None,
        };
        let connected = std::thread::spawn(move || CoopRemote::connect(&config));
        while !connected.is_finished() {
            lobby.pump(&mut shell);
            std::thread::sleep(Duration::from_millis(5));
        }
        let remote = connected.join().unwrap().expect("the lobby answers");
        let mut table = Self {
            shell,
            lobby,
            remote,
            key: [0; 32],
            dir,
        };
        table.until(|t| matches!(t.remote.standing(), Standing::Admitted { .. }));
        table.key = table.career().coop.joiners[0].key;
        assert!(table.lobby.assign(&mut table.shell, &table.key, HIS));
        table
    }

    fn career(&self) -> &Career {
        self.shell.career.as_ref().unwrap()
    }

    fn until(&mut self, done: impl Fn(&Self) -> bool) {
        let end = Instant::now() + Duration::from_secs(20);
        while !done(self) {
            assert!(Instant::now() < end, "{:?}", self.remote.standing());
            self.lobby.pump(&mut self.shell);
            self.remote.pump();
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    /// The player's Mech and the hold as given, sent to him.
    fn deal(&mut self, his: Mech, hold: Vec<Item>, allowance: Allowance) {
        let crew = self.career().hangar[1].assigned_crew;
        let career = self.shell.career.as_mut().unwrap();
        career.balance = 90_000_000;
        career.hangar[1] = Mech {
            assigned_crew: crew,
            ..his
        };
        career.inventory = hold;
        career.coop.joiners[0].spent = 0;
        self.lobby
            .set_allowance(&mut self.shell, &self.key, allowance);
        self.lobby.publish(&self.shell);
        let career = self.career();
        let sent = mercs_campaign::save::encode_coop_mech(&career.hangar[1], &career.inventory);
        let left = career.coop.joiners[0].allowance_left();
        self.until(|t| {
            t.remote.state().is_some_and(|s| {
                (&s.own_mech, &s.inventory) == (&sent.0, &sent.1)
                    && s.roster
                        .iter()
                        .any(|r| r.player && !r.commander && r.allowance_left == left)
            })
        });
    }

    /// The player's lab, from what the lobby sent, as the client opens it.
    fn his_lab(&self) -> Shell {
        let state = self.remote.state().unwrap();
        assert!(state.refits_open);
        let (mech, inventory) =
            mercs_campaign::save::decode_coop_mech(&state.own_mech, &state.inventory).unwrap();
        let left = state
            .roster
            .iter()
            .find(|r| r.player && !r.commander)
            .unwrap()
            .allowance_left;
        Shell::coop_lab(
            SaveStore::new(self.dir.join("lab")),
            &state.company,
            state.balance,
            mech,
            inventory,
            left,
        )
    }

    /// The commander's own lab on the same Mech.
    fn commanders_lab(&self, source: &Archive) -> Shell {
        let mut shell = Shell::new(SaveStore::new(self.dir.join("commander")));
        shell.career = self.shell.career.clone();
        shell.screen = Screen::Bridge;
        shell.select_tab(Tab::MechLab);
        shell.choose_lab_mech(1);
        let _ = shell.mechlab_view(source);
        shell
    }

    /// The refit sent, and the commander's answer.
    fn send(&mut self, lab: &mut Shell) -> Result<i32, String> {
        lab.accept_mechlab();
        let Some(edits) = lab.take_coop_refit() else {
            return Err(format!("not sent: {:?}", lab.notice));
        };
        self.remote
            .send_refit(edits.into_iter().map(mercs_coop::edits::to_wire).collect());
        self.until(|t| !t.remote.refit_waiting());
        self.remote.refit().cloned().unwrap()
    }
}

/// Every slot in use of the Mech, by its section, place and code.
fn slots(lab: &Shell, source: &Archive) -> Vec<(usize, usize, u16)> {
    let view = lab.mechlab_view(source);
    let used = view.sections.iter().flat_map(|s| {
        let used = s.criticals.iter().filter(|c| c.active && c.code != 0);
        used.map(move |c| (s.index, c.slot, c.code))
    });
    used.collect()
}

fn kind(code: u16) -> &'static str {
    match code {
        10_000.. => "ammunition",
        9_550..=9_599 => "CASE",
        9_000..=9_999 => "a kit's slot",
        8_500..=8_999 => "jump jet",
        8_000..=8_499 => "heat sink",
        7_300..=7_999 => "fixed",
        7_000..=7_299 => "MASC",
        _ => "weapon",
    }
}

/// What a lab says to a part's removal: `off`, or why not.
fn removal(mut lab: Shell, section: usize, slot: usize) -> String {
    lab.lab_remove(section, slot);
    if lab.lab_edits().is_empty() {
        lab.notice.unwrap_or_default()
    } else {
        "off".to_owned()
    }
}

/// **Every slot of every Mech**, the hold half full, full at the original's
/// 200 slots and at this game's limit, the Mech fresh or back from a
/// mission, with nothing to spend, a little and no limit: a part comes off
/// in the player's lab where it does in the commander's, whatever his
/// allowance, and only a full hold keeps it on, which his lab says in words
/// of its own. Then everything that comes off, off at once and sent: the
/// commander's career holds the Mech and the hold the player's lab showed.
/// `--nocapture` prints the table.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn a_players_parts_come_off_as_the_commanders_do() {
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ names the archive");
    let bytes = std::fs::read(path).unwrap();
    let source = Archive::open(bytes.clone()).unwrap();
    let mut table = Table::new("table", &bytes);
    let mut rows: BTreeMap<String, usize> = BTreeMap::new();
    let mut wrong = Vec::new();
    let mut stripped = 0;
    let names: Vec<String> = source
        .configurations()
        .map(str::to_ascii_lowercase)
        .filter(|name| name.ends_with("00std"))
        .collect();
    let mut seen = [0; 3];
    for name in &names {
        let Some(chassis) = mercs_campaign::catalog::chassis_by_key(&name[..3]) else {
            continue;
        };
        let base = chassis.technology_base;
        // Every Mech once; two of each technology in every way.
        seen[usize::try_from(base).unwrap()] += 1;
        let whole = seen[usize::try_from(base).unwrap()] <= 2;
        for worn in [false, true] {
            if worn && !whole {
                continue;
            }
            let mut his = mech(&bytes, HIS, base, name);
            if worn {
                his.repair_config = Some(his.config.clone());
                his.repair_levels = Some(lab::repair_levels(&his.config));
                his.lab_committed = true;
                for piece in &mut his.config.pieces {
                    piece.armor /= 2;
                }
            }
            for stock in [100, 200, DROPSHIP_CAPACITY_SLOTS] {
                let full = stock >= DROPSHIP_CAPACITY_SLOTS;
                for allowance in [
                    Allowance::Limit(0),
                    Allowance::Limit(200_000),
                    Allowance::Unlimited,
                ] {
                    if !whole && (stock != 100 || allowance != Allowance::Unlimited) {
                        continue;
                    }
                    table.deal(his.clone(), hold(stock), allowance);
                    let mut asked = BTreeSet::new();
                    for (section, slot, code) in slots(&table.his_lab(), &source) {
                        if !asked.insert((section, code)) {
                            continue;
                        }
                        let own = removal(table.commanders_lab(&source), section, slot);
                        let said = removal(table.his_lab(), section, slot);
                        let kind = kind(code);
                        let loose = !matches!(kind, "fixed" | "a kit's slot");
                        let as_wanted = if !loose {
                            said == own && said != "off"
                        } else if full {
                            own != "off" && said == HOLD_FULL
                        } else {
                            own == "off" && said == "off"
                        };
                        if !as_wanted {
                            wrong.push(format!(
                                "{name} worn {worn} hold {stock} {allowance:?}: {kind} {code}: player {said:?}, commander {own:?}"
                            ));
                        }
                        let row = format!(
                            "{kind:12} | technology {base} | worn {worn} | hold {stock} | {allowance:?} | player: {said} | commander: {own}"
                        );
                        *rows.entry(row).or_default() += 1;
                    }
                    if full {
                        continue;
                    }
                    let mut lab = table.his_lab();
                    for (section, slot, _) in slots(&lab, &source) {
                        lab.lab_remove(section, slot);
                    }
                    let parts = |lab: &Shell| -> usize {
                        let rows = lab.mechlab_view(&source).inventory;
                        rows.iter().map(|row| row.quantity).sum()
                    };
                    let wanted = (lab.lab_bench().unwrap().config.clone(), parts(&lab));
                    let sent = table.send(&mut lab);
                    let career = table.career();
                    let held = (career.hangar[1].config.clone(), career.inventory.len());
                    match (&sent, allowance) {
                        (Ok(_), Allowance::Unlimited) if held == wanted => stripped += 1,
                        (Err(why), Allowance::Limit(_)) if why.contains("your allowance has") => {}
                        // The lab's own gate, which holds the commander too.
                        (Err(why), _) if why.contains("Over chassis tonnage") => {}
                        _ => wrong.push(format!(
                            "{name} worn {worn} hold {stock} {allowance:?}: everything off: {sent:?}, the same {}",
                            held == wanted
                        )),
                    }
                }
            }
        }
    }
    for (row, count) in rows {
        println!("{count:4} {row}");
    }
    println!("{stripped} times everything off, taken by the commander");
    assert!(
        wrong.is_empty(),
        "{} wrong:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
    assert!(stripped > 49, "{stripped}");
}
