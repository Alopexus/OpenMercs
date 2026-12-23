//! **A joining player's co-op lobby in the client** (ADR 0222 §4, §11):
//! JOIN CO-OP on the title's MULTIPLAYER page connects to the commander's
//! lobby at the page's address (on a thread of its own, so the frame never
//! waits on the handshake), and while a lobby is held the page draws the
//! lobby's four panes (`net_page.rs`). Pumped from the shell's loop on every
//! pass. **A launch** the lobby sends becomes the page's join
//! ([`crate::net_shell::Page::join_with`]): the shell's loop leaves for the
//! match by the net game's path, as JOIN does, and comes back to the page,
//! the lobby still held, for the debrief and the next contract.
//!
//! The hello proves the key the match's hello will (`net_play`'s identity
//! file, `MERCS_NET_IDENTITY` when set), so the match host seats this player
//! in their own lance place.

use std::cell::RefCell;
use std::net::SocketAddr;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::{Duration, Instant};

use mercs_coop::remote::{CoopRemote, Heard, RemoteConfig, Standing};

use mercs_net::coop::{CoopState, RosterRow};

/// Missing or disconnected crew is pending. Only a real guest row may grant
/// unlimited funds (None) or explicitly grant zero (Some(0)).
pub(crate) fn guest(state: &CoopState, crew: i32) -> Option<&RosterRow> {
    state
        .roster
        .iter()
        .find(|r| r.crew == crew && r.player && !r.commander && r.connected)
}

/// A refit message carries edits only. Tie the working copy to the records
/// it was made from, including the assignment the player actually clicked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Assignment {
    crew: i32,
    mech: i32,
    /// The lobby takes no refits now: a lab opened on this sets weapon
    /// groups and fire modes alone, which the commander takes between a
    /// contract's missions and answers with his reason otherwise.
    groups_only: bool,
}

impl Assignment {
    pub(crate) fn current(state: &CoopState, crew: i32) -> Option<Self> {
        if state.own_mech.is_empty() {
            return None;
        }
        let mech = guest(state, crew)?.mech.as_ref()?.0;
        Some(Self {
            crew,
            mech,
            groups_only: !state.refits_open,
        })
    }

    /// Whether a lab opened on it may only set weapon groups.
    pub(crate) fn groups_only(&self) -> bool {
        self.groups_only
    }
}

struct WorkingCopy {
    assignment: Assignment,
    mech: Vec<u8>,
    inventory: Vec<u8>,
}

impl WorkingCopy {
    fn current(&self, state: &CoopState, crew: i32) -> bool {
        // A groups' lab stays good when refits open; a refit's does not when
        // they shut.
        Assignment::current(state, crew).is_some_and(|now| {
            (now.crew, now.mech) == (self.assignment.crew, self.assignment.mech)
                && (self.assignment.groups_only || !now.groups_only)
        }) && state.own_mech == self.mech
            && state.inventory == self.inventory
    }
}

/// How often the lobby is looked at from the shell's loop.
const PUMP_EVERY: Duration = Duration::from_millis(50);

/// The player's lobby, kept between frames.
#[derive(Default)]
pub(crate) struct Lobby {
    connecting: Option<(String, Receiver<Result<CoopRemote, String>>)>,
    remote: Option<CoopRemote>,
    /// The name joined under, for the match's hello.
    name: String,
    /// The lobby's password as typed (empty for none), for the match's
    /// hello: the match host asks the same one.
    password: String,
    last_pump: Option<Instant>,
    /// What the pump last saw, to tell the loop when to draw.
    revision: u64,
    shown: u64,
    /// The chat line being written.
    pub draft: String,
    /// Why the join failed or the lobby was lost.
    pub error: Option<String>,
    /// Whether the ASK FOR ANOTHER list is open.
    pub asking: bool,
    /// MECHLAB pressed: the lab to be swapped in on the loop's next pass.
    pub open_lab: Option<Assignment>,
    /// **The player's own shell, parked** while their co-op Mechlab (a
    /// scratch shell) stands in the run loop's place (C12f).
    parked: Option<(mercs_shell::Shell, WorkingCopy)>,
}

thread_local! {
    static LOBBY: RefCell<Lobby> = RefCell::new(Lobby::default());
}

pub(crate) fn with<R>(f: impl FnOnce(&mut Lobby) -> R) -> R {
    LOBBY.with(|l| f(&mut l.borrow_mut()))
}

/// Whether a lobby is held or being joined: the MULTIPLAYER page draws it.
pub(crate) fn active() -> bool {
    with(|l| l.remote.is_some() || l.connecting.is_some())
}

impl Lobby {
    /// **JOIN CO-OP**: connect to the lobby at `address` as `name`, with
    /// the page's `password` (empty for none).
    pub(crate) fn join(&mut self, address: &str, name: &str, prj_hash: [u8; 32], password: &str) {
        if self.remote.is_some() || self.connecting.is_some() {
            return;
        }
        let lobby: SocketAddr = match mercs_net::book::parse_address(address.trim()) {
            Ok(at) => at,
            Err(e) => {
                self.error = Some(format!("{address}: {e}"));
                return;
            }
        };
        self.join_at(lobby, None, name, prj_hash, password);
    }

    /// **JOIN CO-OP on a lobby the LAN list found** (ADR 0299): the typed
    /// address's join, at the address its reply names, with its
    /// certificate pinned.
    pub(crate) fn join_found(
        &mut self,
        server: &mercs_net::discovery::LanServer,
        name: &str,
        prj_hash: [u8; 32],
        password: &str,
    ) {
        if self.remote.is_some() || self.connecting.is_some() {
            return;
        }
        let fingerprint = Some(server.info.fingerprint);
        self.join_at(
            server.lobby_address(),
            fingerprint,
            name,
            prj_hash,
            password,
        );
    }

    /// The co-op join at `lobby`, its certificate pinned when known.
    fn join_at(
        &mut self,
        lobby: SocketAddr,
        fingerprint: Option<[u8; 32]>,
        name: &str,
        prj_hash: [u8; 32],
        password: &str,
    ) {
        let Some(identity) = crate::net_play::identity_file() else {
            self.error = Some("No place for this computer's identity.".into());
            return;
        };
        let config = RemoteConfig {
            lobby,
            fingerprint,
            name: name.to_owned(),
            identity,
            prj_hash,
            build: mercs_server::host::BUILD.to_owned(),
            password: (!password.is_empty()).then(|| password.to_owned()),
        };
        let (send, receive) = channel();
        std::thread::spawn(move || {
            let joined = CoopRemote::connect(&config).map_err(|e| e.to_string());
            let _ = send.send(joined);
        });
        println!("coop: joining the lobby at {lobby} as {name}");
        self.name = name.to_owned();
        self.password = password.to_owned();
        self.error = None;
        self.connecting = Some((lobby.to_string(), receive));
        self.revision += 1;
    }

    /// **JOIN CO-OP on a listed lobby** (the master's `coop` row): the way
    /// in a listed game takes (directly, then through its host's router,
    /// ADR 0160) with the row's certificate pinned, then the lobby's hello
    /// with the page's `password`. The same lobby page follows.
    pub(crate) fn join_listed(
        &mut self,
        row: &crate::net_browser::Listed,
        master: &str,
        name: &str,
        prj_hash: [u8; 32],
        password: &str,
    ) {
        if self.remote.is_some() || self.connecting.is_some() {
            return;
        }
        let Ok(endpoint) = row.endpoint.parse::<SocketAddr>() else {
            self.error = Some(format!("{}: not an address", row.endpoint));
            return;
        };
        let Some(identity) = crate::net_play::identity_file() else {
            self.error = Some("No place for this computer's identity.".into());
            return;
        };
        let (id, fingerprint, master) = (row.id.clone(), row.fingerprint, master.to_owned());
        let config = RemoteConfig {
            lobby: endpoint,
            fingerprint: Some(fingerprint),
            name: name.to_owned(),
            identity,
            prj_hash,
            build: mercs_server::host::BUILD.to_owned(),
            password: (!password.is_empty()).then(|| password.to_owned()),
        };
        let (send, receive) = channel();
        std::thread::spawn(move || {
            let master = mercs_master::Master::new(&master).ok();
            let reached = mercs_master::reach::connect(
                master.as_ref(),
                &id,
                endpoint,
                fingerprint,
                mercs_net::transport::TransportOptions::default(),
                &mercs_master::reach::ReachOptions::default(),
                &mut |_| {},
            );
            let joined = match reached {
                Ok((lobby, client)) => CoopRemote::over(client, &RemoteConfig { lobby, ..config })
                    .map_err(|e| e.to_string()),
                Err(e) => Err(e.plain()),
            };
            let _ = send.send(joined);
        });
        println!(
            "coop: joining the listed lobby {} at {endpoint} as {name}",
            row.name
        );
        self.name = name.to_owned();
        self.password = password.to_owned();
        self.error = None;
        self.connecting = Some((endpoint.to_string(), receive));
        self.revision += 1;
    }

    /// LEAVE: the lobby let go.
    pub(crate) fn leave(&mut self) {
        if let Some(remote) = self.remote.take() {
            remote.leave("the player left the lobby");
            println!("coop: left the lobby");
        }
        self.connecting = None;
        self.asking = false;
        self.open_lab = None;
        self.revision += 1;
    }

    pub(crate) fn remote(&mut self) -> Option<&mut CoopRemote> {
        self.remote.as_mut()
    }

    /// Where the join is going, while it connects.
    pub(crate) fn connecting(&self) -> Option<&str> {
        self.connecting.as_ref().map(|(at, _)| at.as_str())
    }

    /// **One look at the lobby** from the shell's loop, held to every
    /// [`PUMP_EVERY`]; a launch heard handed to the MULTIPLAYER page's
    /// join. Whether anything changed and wants drawing.
    pub(crate) fn pump(&mut self, now: Instant) -> bool {
        if self
            .last_pump
            .is_some_and(|t| now.duration_since(t) < PUMP_EVERY)
        {
            return false;
        }
        self.last_pump = Some(now);
        if let Some((_, receive)) = &self.connecting {
            match receive.try_recv() {
                Ok(Ok(remote)) => {
                    println!("coop: connected to the lobby");
                    self.remote = Some(remote);
                    self.connecting = None;
                    self.revision += 1;
                }
                Ok(Err(why)) => {
                    self.error = Some(format!("The lobby did not answer: {why}"));
                    self.connecting = None;
                    self.revision += 1;
                }
                Err(TryRecvError::Empty) => {}
                Err(TryRecvError::Disconnected) => {
                    self.connecting = None;
                    self.revision += 1;
                }
            }
        }
        let Some(remote) = self.remote.as_mut() else {
            return self.take_revision();
        };
        let heard = remote.pump();
        for h in &heard {
            match h {
                Heard::Launch(_) => {
                    if let Some(launch) = remote.take_launch() {
                        println!("coop: launched into {} at {}", launch.scene, launch.at);
                        let mut arguments = vec![
                            "--connect".to_owned(),
                            launch.at.to_string(),
                            "--fingerprint".to_owned(),
                            mercs_net::identity::hex(&launch.fingerprint),
                            "--name".to_owned(),
                            self.name.clone(),
                            "--net-shell".to_owned(),
                        ];
                        // The match host asks the lobby's password too.
                        if !self.password.is_empty() {
                            arguments.extend(["--net-password".to_owned(), self.password.clone()]);
                        }
                        let said = format!("the co-op mission {}", launch.scene);
                        crate::net_shell::with(|page| page.join_with(arguments, said));
                    }
                }
                Heard::Standing(Standing::Refused(reason)) => {
                    self.error = Some(format!("The lobby refused: {}", reason.message()));
                }
                Heard::Standing(Standing::Lost(reason)) => {
                    self.error = Some(format!("The lobby closed: {reason}"));
                }
                _ => {}
            }
        }
        if matches!(remote.standing(), Standing::Refused(_) | Standing::Lost(_)) {
            self.remote = None;
            self.open_lab = None;
            self.asking = false;
        }
        if !heard.is_empty() {
            self.revision += 1;
        }
        self.take_revision()
    }

    /// **The player's Mechlab in and out** (ADR 0222 §11, C12f), on the
    /// shell's loop with its own shell: MECHLAB swaps in a scratch shell
    /// made from the lobby's records (`Shell::coop_lab`, its saves in a
    /// temporary folder), so the room, the music and the Mechlab screen are
    /// the career's own; SEND TO COMMANDER sends its edits and BACK TO LOBBY
    /// leaves, each swapping the player's own shell back, as does losing the
    /// lobby. Whether the shell changed.
    pub(crate) fn swap_lab(&mut self, shell: &mut mercs_shell::Shell) -> bool {
        if let Some((parked, copy)) = self.parked.as_mut() {
            let current = self.remote.as_ref().and_then(|remote| {
                let Standing::Admitted { crew } = *remote.standing() else {
                    return None;
                };
                let state = remote.state()?;
                if remote.refit_waiting() || !copy.current(state, crew) {
                    return None;
                }
                Some((state.balance, guest(state, crew)?.allowance_left))
            });
            if !shell.coop_lab_leaving() {
                if let Some((balance, left)) = current {
                    let changed = shell.refresh_coop_funds(balance, left);
                    let Some(edits) = shell.take_coop_refit() else {
                        return changed;
                    };
                    if let Some(remote) = self.remote.as_mut() {
                        println!("coop: a refit of {} edit(s) sent", edits.len());
                        remote.send_refit(
                            edits.into_iter().map(mercs_coop::edits::to_wire).collect(),
                        );
                    }
                } else if self.remote.is_some() {
                    self.error = Some("Refit closed because the lobby changed. Check your assignment and reopen the lab.".into());
                }
            }
            std::mem::swap(shell, parked);
            self.parked = None;
            self.revision += 1;
            return true;
        }
        let Some(request) = self.open_lab.take() else {
            return false;
        };
        match self.lab_shell(request) {
            Ok((mut lab, copy)) => {
                self.error = None;
                std::mem::swap(shell, &mut lab);
                self.parked = Some((lab, copy));
                println!("coop: the player's Mechlab opened");
                true
            }
            Err(why) => {
                self.error = Some(why);
                self.revision += 1;
                true
            }
        }
    }

    /// Whether the player's Mechlab stands in the shell's place.
    pub(crate) fn in_lab(&self) -> bool {
        self.parked.is_some()
    }

    /// The scratch shell of the player's Mechlab, from the lobby's records.
    fn lab_shell(&self, request: Assignment) -> Result<(mercs_shell::Shell, WorkingCopy), String> {
        let remote = self.remote.as_ref().ok_or("No lobby is held.")?;
        let Standing::Admitted { crew } = remote.standing().clone() else {
            return Err("Not admitted yet.".into());
        };
        let state = remote.state().ok_or("The lobby has said nothing yet.")?;
        if remote.refit_waiting() || Assignment::current(state, crew) != Some(request.clone()) {
            return Err("Refit unavailable. Check your assignment and try again.".into());
        }
        let (mech, inventory) =
            mercs_campaign::save::decode_coop_mech(&state.own_mech, &state.inventory)
                .map_err(|e| format!("Your Mech's record did not read: {e:?}"))?;
        if mech.identity != Some(request.mech) {
            return Err("Waiting for your assigned Mech.".into());
        }
        let left = guest(state, crew)
            .ok_or("Waiting for your roster entry.")?
            .allowance_left;
        let groups_only = request.groups_only;
        let copy = WorkingCopy {
            assignment: request,
            mech: state.own_mech.clone(),
            inventory: state.inventory.clone(),
        };
        let folder = std::env::temp_dir().join(format!("mercs-coop-lab-{}", std::process::id()));
        let store = mercs_shell::saves::SaveStore::new(folder);
        let lab = mercs_shell::Shell::coop_lab(
            store,
            &state.company,
            state.balance,
            mech,
            inventory,
            left,
        );
        Ok((
            if groups_only {
                lab.coop_lab_groups_only()
            } else {
                lab
            },
            copy,
        ))
    }

    /// Mark the page drawn after a press (the page's own change).
    pub(crate) fn touched(&mut self) {
        self.revision += 1;
    }

    fn take_revision(&mut self) -> bool {
        let changed = self.revision != self.shown;
        self.shown = self.revision;
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state() -> CoopState {
        CoopState {
            company: String::new(),
            balance: 100_000,
            roster: vec![RosterRow {
                crew: 1,
                name: "Guest".into(),
                commander: false,
                player: true,
                connected: true,
                ready: false,
                mech: None,
                loan: false,
                allowance_left: Some(0),
            }],
            bay: vec![],
            contract: None,
            own_mech: vec![],
            inventory: vec![2],
            refits_open: true,
        }
    }

    #[test]
    fn assignment_and_allowance_can_arrive_in_either_order() {
        for funds_first in [false, true] {
            let mut s = state();
            if funds_first {
                s.roster[0].allowance_left = Some(25_000);
            }
            assert!(Assignment::current(&s, 1).is_none());
            s.roster[0].mech = Some((7, "First".into()));
            assert!(Assignment::current(&s, 1).is_none());
            s.own_mech.push(7);
            let copy = WorkingCopy {
                assignment: Assignment::current(&s, 1).unwrap(),
                mech: s.own_mech.clone(),
                inventory: s.inventory.clone(),
            };
            assert_eq!(
                guest(&s, 1).unwrap().allowance_left,
                Some(if funds_first { 25_000 } else { 0 })
            );
            s.roster[0].allowance_left = Some(25_000);
            assert!(copy.current(&s, 1));
            assert_eq!(guest(&s, 1).unwrap().allowance_left, Some(25_000));
            s.roster[0].allowance_left = None;
            assert!(copy.current(&s, 1));
            assert_eq!(guest(&s, 1).unwrap().allowance_left, None);
        }
    }

    #[test]
    fn stale_work_cannot_follow_a_different_assignment_or_connection() {
        let mut s = state();
        s.roster[0].mech = Some((7, "First".into()));
        s.own_mech.push(7);
        let copy = WorkingCopy {
            assignment: Assignment::current(&s, 1).unwrap(),
            mech: s.own_mech.clone(),
            inventory: s.inventory.clone(),
        };
        assert!(guest(&s, 2).is_none());
        for change in [
            |s: &mut CoopState| s.roster.clear(),
            |s: &mut CoopState| s.roster[0].connected = false,
            |s: &mut CoopState| s.roster[0].player = false,
            |s: &mut CoopState| s.roster[0].commander = true,
            |s: &mut CoopState| s.roster[0].mech = None,
            |s: &mut CoopState| s.roster[0].mech = Some((8, "Second".into())),
            |s: &mut CoopState| s.own_mech.push(9),
            |s: &mut CoopState| s.inventory.clear(),
            |s: &mut CoopState| s.refits_open = false,
        ] {
            let mut changed = s.clone();
            change(&mut changed);
            assert!(!copy.current(&changed, 1));
        }
        // Refits shut: a new lab is a groups' one, and it stays good when
        // they open again.
        let mut shut = s.clone();
        shut.refits_open = false;
        let groups = WorkingCopy {
            assignment: Assignment::current(&shut, 1).unwrap(),
            mech: shut.own_mech.clone(),
            inventory: shut.inventory.clone(),
        };
        assert!(groups.assignment.groups_only() && !copy.assignment.groups_only());
        assert!(groups.current(&shut, 1) && groups.current(&s, 1));
        let mut lobby = Lobby {
            open_lab: Some(copy.assignment),
            ..Lobby::default()
        };
        lobby.leave();
        assert!(lobby.open_lab.is_none());
        assert!(Assignment::current(&s, 1).is_some());
    }
}
