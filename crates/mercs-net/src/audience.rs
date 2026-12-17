//! Who receives what: each server message's recipients, and the per-client
//! snapshot built from that player's own perception and nothing else (the
//! plan's *Only what a player is entitled to know*).
//!
//! | Message | Recipients |
//! | --- | --- |
//! | [`ServerWelcome`](crate::msg::ServerWelcome), [`Refusal`](crate::msg::Refusal) | the connecting client only |
//! | [`Snapshot`] | its one client; built by [`snapshot_for`] |
//! | its actors | those relevant to that client (in view or on its contact list) |
//! | its [`OwnStatus`] | the Mech's own player only |
//! | its [`TargetStatus`] | a player whose lock is on that actor only |
//! | its fire events | clients to whom the shooter is relevant |
//! | its impact events | clients to whom the target (or, for a miss, the shooter) is relevant |
//! | [`ChatRelay`] with [`ChatScope::All`] | every player |
//! | [`ChatRelay`] with [`ChatScope::Team`] | the sender's team |
//! | [`LobbyState`](crate::msg::LobbyState) | every player; built by [`lobby_for`] with no address or key |
//!
//! The server's own picture of a player ([`Player`]) holds the address and
//! key; no wire type has a field for either, and the tests check that no
//! byte any client receives carries another player's address.

use std::collections::{BTreeMap, BTreeSet};
use std::net::SocketAddr;

use crate::delta::{ActorId, ActorState, View};
use crate::msg::{
    ChatRelay, ChatScope, Event, LobbyPlayer, LobbyState, OwnStatus, Slot, Snapshot, TargetStatus,
    Team, Tick,
};

/// The server's record of a connected player. Never sent as it stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Player {
    pub slot: Slot,
    pub name: String,
    pub team: Team,
    pub mech_name: String,
    pub ready: bool,
    /// The player's Mech in the match, once spawned.
    pub mech: Option<ActorId>,
    /// The actor the player's lock is on.
    pub locked_target: Option<ActorId>,
    /// Server-side only: where the player's packets come from.
    pub address: SocketAddr,
    /// Server-side only: the player's identity key.
    pub public_key: [u8; 32],
}

/// Every connected player, by slot.
pub type Roster = BTreeMap<Slot, Player>;

/// The actors relevant to each player this tick: in their visual range or
/// on their sensor contact list (computed by the simulation per observer;
/// a later layer fills it).
pub type Relevance = BTreeMap<Slot, BTreeSet<ActorId>>;

/// An actor as the server holds it: what anyone who sees it may draw, and
/// what only its own pilot (or a pilot locked on it) may know.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ServerActor {
    pub public: ActorState,
    /// Its pilot's private state, for a Mech: heat, ammunition, loadout's
    /// cycles, armour and structure.
    pub private: Option<OwnStatus>,
    /// The target pane's readout of it.
    pub pane: Option<TargetStatus>,
}

/// Recipients of a server message.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Audience {
    One(Slot),
    Team(Team),
    All,
    /// Every player to whom this actor is relevant.
    Sees(ActorId),
}

impl Audience {
    pub fn includes(&self, player: &Player, relevance: &Relevance) -> bool {
        match *self {
            Self::One(s) => player.slot == s,
            Self::Team(t) => player.team == t,
            Self::All => true,
            Self::Sees(a) => relevance.get(&player.slot).is_some_and(|r| r.contains(&a)),
        }
    }

    /// The slots it names, in order.
    pub fn slots(&self, roster: &Roster, relevance: &Relevance) -> Vec<Slot> {
        roster
            .values()
            .filter(|p| self.includes(p, relevance))
            .map(|p| p.slot)
            .collect()
    }
}

impl ChatRelay {
    /// A team line goes to the sender's team; an all line to everyone.
    pub fn audience(&self, roster: &Roster) -> Audience {
        match self.scope {
            ChatScope::All => Audience::All,
            ChatScope::Team => match roster.get(&self.from) {
                Some(p) => Audience::Team(p.team),
                // A sender who left: nobody, rather than everybody.
                None => Audience::One(Slot::MAX),
            },
        }
    }
}

impl Event {
    /// A fire event to whoever sees the shooter; an impact to whoever sees
    /// what it hit (or, for a miss, the shooter).
    pub fn audience(&self) -> Audience {
        match self {
            Event::Fire(f) => Audience::Sees(f.shooter),
            Event::Impact(i) => Audience::Sees(i.target.unwrap_or(i.shooter)),
            // What the server tells a pilot of his own Mech: to him alone.
            Event::Told(t) => Audience::One(t.slot),
        }
    }
}

/// The lobby as players see it: slot, name, team, Mech, ready.
pub fn lobby_for(roster: &Roster, map: &str, mode: u8) -> LobbyState {
    LobbyState {
        map: map.to_owned(),
        mode,
        players: roster
            .values()
            .map(|p| LobbyPlayer {
                slot: p.slot,
                name: p.name.clone(),
                team: p.team,
                mech: p.mech_name.clone(),
                ready: p.ready,
            })
            .collect(),
    }
}

/// The snapshot content for one player: the actors relevant to them, the
/// events they are an audience for, their own Mech's private state and
/// their locked target's pane readout, and nothing else. `seq`, `tick` and
/// `input_ack` are the caller's, and so is `input_repeats` (left `None`).
pub fn snapshot_for(
    player: &Player,
    world: &BTreeMap<ActorId, ServerActor>,
    relevance: &Relevance,
    events: &[Event],
    seq: u32,
    tick: Tick,
    input_ack: Option<Tick>,
) -> Snapshot {
    let empty = BTreeSet::new();
    let relevant = relevance.get(&player.slot).unwrap_or(&empty);
    let mut view: View = relevant
        .iter()
        .filter_map(|id| world.get(id).map(|a| (*id, a.public)))
        .collect();
    // The player's own Mech is always in their view.
    if let Some(own) = player.mech.and_then(|m| world.get(&m).map(|a| (m, a))) {
        view.insert(own.0, own.1.public);
    }
    let own = player
        .mech
        .and_then(|m| world.get(&m))
        .and_then(|a| a.private.clone());
    // The target pane: only for a locked target the player can see. **A
    // lock that is no actor at all** (a static or a nav point: an actor's id
    // is its own family's, so the two cannot meet) is told with an empty
    // pane: the client sets its lock from the id (the owner's co-op pass 4,
    // 2026-11-29: bet4's rescue helicopter, a static the server locked for
    // both players, was never shown held on either client).
    let target = match player.locked_target {
        Some(t) if world.contains_key(&t) => Some(t)
            .filter(|t| view.contains_key(t))
            .and_then(|t| world.get(&t))
            .and_then(|a| a.pane.clone()),
        Some(t) => Some(TargetStatus {
            target: t,
            armour: Vec::new(),
            internal: Vec::new(),
        }),
        None => None,
    };
    let events = events
        .iter()
        .filter(|e| e.audience().includes(player, relevance) || own_event(player, e))
        .copied()
        .collect();
    Snapshot {
        watched: None,
        seq,
        tick,
        input_ack,
        input_repeats: None,
        dropped: 0,
        scenery: Vec::new(),
        view,
        events,
        own,
        target,
    }
}

/// The player's own shots and the hits on their own Mech always reach
/// them, relevance or not.
fn own_event(player: &Player, e: &Event) -> bool {
    let Some(m) = player.mech else { return false };
    match e {
        Event::Fire(f) => f.shooter == m,
        Event::Impact(i) => i.target == Some(m) || i.shooter == m,
        Event::Told(_) => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::delta::{DeltaReceiver, DeltaSender};
    use crate::msg::{FireEvent, ImpactEvent, ServerReliable};
    use std::net::{IpAddr, Ipv4Addr};

    /// Four players, two teams; each flies Mech `100 + slot`.
    fn roster() -> Roster {
        (0..4u8)
            .map(|s| {
                (
                    s,
                    Player {
                        slot: s,
                        name: format!("pilot{s}"),
                        team: s % 2,
                        mech_name: "Timber Wolf".into(),
                        ready: true,
                        mech: Some(100 + u32::from(s)),
                        locked_target: None,
                        address: SocketAddr::new(
                            IpAddr::V4(Ipv4Addr::new(203, 0, 113, 10 + s)),
                            47100 + 7 * u16::from(s) + 1,
                        ),
                        public_key: [0xa0 + s; 32],
                    },
                )
            })
            .collect()
    }

    /// Every Mech carries private state with values unique to it, so a leak
    /// is visible as a value.
    fn world() -> BTreeMap<ActorId, ServerActor> {
        (0..4u32)
            .map(|s| {
                let id = 100 + s;
                (
                    id,
                    ServerActor {
                        public: ActorState {
                            class: s as u16,
                            position: [s * 1000, 0, 0],
                            ..Default::default()
                        },
                        private: Some(OwnStatus {
                            heat: 5000 + s as u16,
                            ammo: vec![600 + s as u16],
                            weapon_cycles: vec![s as u8],
                            armour: vec![700 + s as u16; 8],
                            internal: vec![800 + s as u16; 8],
                            motion: None,
                            ending: Default::default(),
                            lock: Default::default(),
                            damage: Default::default(),
                            locked_on_by: Vec::new(),
                            groups: Default::default(),
                        }),
                        pane: Some(TargetStatus {
                            target: id,
                            armour: vec![10 + s as u8; 8],
                            internal: vec![20 + s as u8; 8],
                        }),
                    },
                )
            })
            .chain([(
                900,
                ServerActor {
                    public: ActorState {
                        class: 99,
                        ..Default::default()
                    },
                    private: None,
                    pane: None,
                },
            )])
            .collect()
    }

    /// Slot 0 sees Mechs 101 and the building 900; slot 1 sees 100; slot 2
    /// sees nothing but itself; slot 3 sees everything.
    fn relevance() -> Relevance {
        BTreeMap::from([
            (0, BTreeSet::from([101, 900])),
            (1, BTreeSet::from([100])),
            (2, BTreeSet::new()),
            (3, BTreeSet::from([100, 101, 102, 900])),
        ])
    }

    fn events() -> Vec<Event> {
        vec![
            Event::Fire(FireEvent {
                id: 1,
                tick: 10,
                shooter: 101,
                weapon: 0,
                aim: [0; 3],
                target: None,
                first_of_cycle: true,
            }),
            Event::Impact(ImpactEvent {
                id: 2,
                tick: 11,
                position: [0; 3],
                kind: 1,
                target: Some(100),
                shooter: 101,
            }),
            Event::Fire(FireEvent {
                id: 3,
                tick: 12,
                shooter: 102,
                weapon: 1,
                aim: [0; 3],
                target: Some(100),
                first_of_cycle: false,
            }),
            Event::Impact(ImpactEvent {
                id: 4,
                tick: 13,
                position: [0; 3],
                kind: 2,
                target: None,
                shooter: 103,
            }),
        ]
    }

    /// Build, encode and decode each player's snapshot, as the wire would
    /// carry it, and return what each client decoded with the raw bytes.
    fn delivered(roster: &Roster) -> BTreeMap<Slot, (Snapshot, Vec<u8>)> {
        let world = world();
        let rel = relevance();
        let ev = events();
        roster
            .values()
            .map(|p| {
                let s = snapshot_for(p, &world, &rel, &ev, 1, 20, None);
                let bytes = s.encode(&mut DeltaSender::new(4));
                let back = Snapshot::decode(&bytes, &mut DeltaReceiver::new(4)).unwrap();
                (p.slot, (back, bytes))
            })
            .collect()
    }

    #[test]
    fn a_snapshot_holds_only_relevant_actors_and_the_players_own() {
        let r = roster();
        let got = delivered(&r);
        let ids = |s: Slot| got[&s].0.view.keys().copied().collect::<Vec<_>>();
        assert_eq!(ids(0), vec![100, 101, 900]);
        assert_eq!(ids(1), vec![100, 101]);
        assert_eq!(ids(2), vec![102]);
        assert_eq!(ids(3), vec![100, 101, 102, 103, 900]);
    }

    #[test]
    fn heat_ammo_and_internal_damage_reach_only_the_mechs_own_player() {
        let r = roster();
        for (slot, (snap, _)) in delivered(&r) {
            let own = snap.own.expect("every player gets their own status");
            assert_eq!(
                own.heat,
                5000 + u16::from(slot),
                "slot {slot} got another Mech's heat"
            );
            assert_eq!(own.ammo, vec![600 + u16::from(slot)]);
            assert_eq!(own.internal, vec![800 + u16::from(slot); 8]);
            // No other snapshot field can carry a private value: the public
            // record has no field for one. Check the decoded values anyway.
            for (id, a) in &snap.view {
                assert_eq!(a, &world()[id].public);
            }
        }
    }

    /// Audit step: 2 tests folded into one; each block is one of them, named in its
    /// assertion messages.
    #[test]
    fn the_locked_target_panes_hold() {
        // section_damage_goes_only_to_a_player_locked_on_it
        {
            let mut r = roster();
            // Slot 0 locks Mech 101 (visible to it); slot 2 locks 100 (not
            // visible to it); slot 1 locks nothing.
            r.get_mut(&0).unwrap().locked_target = Some(101);
            r.get_mut(&2).unwrap().locked_target = Some(100);
            let got = delivered(&r);
            let t0 = got[&0].0.target.clone().expect("slot 0's lock is visible");
            assert_eq!(
                t0.target, 101,
                "section_damage_goes_only_to_a_player_locked_on_it"
            );
            assert_eq!(
                t0.internal,
                vec![21; 8],
                "section_damage_goes_only_to_a_player_locked_on_it"
            );
            assert!(
                got[&1].0.target.is_none(),
                "section_damage_goes_only_to_a_player_locked_on_it"
            );
            assert!(
                got[&2].0.target.is_none(),
                "section_damage_goes_only_to_a_player_locked_on_it: a lock on what it cannot see shows nothing"
            );
            assert!(
                got[&3].0.target.is_none(),
                "section_damage_goes_only_to_a_player_locked_on_it"
            );
        }
        // a_lock_on_no_actor_is_told_with_an_empty_pane
        // **A lock on a static or a nav point** (no actor of that id) is told
        // with an empty pane, whatever the player's view: the client's HUD boxes
        // it from the id (the owner's co-op pass 4: bet4's rescue helicopter).
        {
            let mut r = roster();
            // A static's handle (family 0x400) and a nav point's (0x100).
            r.get_mut(&0).unwrap().locked_target = Some(0x414);
            r.get_mut(&2).unwrap().locked_target = Some(0x101);
            let got = delivered(&r);
            let static_lock = got[&0].0.target.clone().expect("a static's lock is told");
            assert_eq!(
                static_lock.target, 0x414,
                "a_lock_on_no_actor_is_told_with_an_empty_pane"
            );
            assert!(
                static_lock.armour.is_empty() && static_lock.internal.is_empty(),
                "a_lock_on_no_actor_is_told_with_an_empty_pane"
            );
            let marker = got[&2]
                .0
                .target
                .clone()
                .expect("a nav point's lock is told");
            assert_eq!(
                marker.target, 0x101,
                "a_lock_on_no_actor_is_told_with_an_empty_pane"
            );
            assert!(
                got[&1].0.target.is_none(),
                "a_lock_on_no_actor_is_told_with_an_empty_pane: no lock, nothing told"
            );
        }
    }

    #[test]
    fn events_reach_only_their_audience_plus_the_players_own() {
        let r = roster();
        let got = delivered(&r);
        let ids = |s: Slot| got[&s].0.events.iter().map(Event::id).collect::<Vec<_>>();
        // Slot 0 sees 101 (fire 1); the impact on 100 is on 0's own Mech.
        assert_eq!(ids(0), vec![1, 2]);
        // Slot 1 sees 100 (impact 2) and fires none; 101's own fire is its own.
        assert_eq!(ids(1), vec![1, 2]);
        // Slot 2 sees nothing, but fire 3 is its own shot.
        assert_eq!(ids(2), vec![3]);
        // Slot 3 sees 100, 101, 102; impact 4 is its own miss.
        assert_eq!(ids(3), vec![1, 2, 3, 4]);
        // Every event outside a client's audience and not its own is absent.
        let rel = relevance();
        for (slot, (snap, _)) in &got {
            let p = &r[slot];
            for e in events() {
                let should = e.audience().includes(p, &rel) || own_event(p, &e);
                assert_eq!(
                    snap.events.contains(&e),
                    should,
                    "slot {slot}, event {}",
                    e.id()
                );
            }
        }
    }

    #[test]
    fn team_chat_reaches_the_team_and_all_chat_everyone() {
        let r = roster();
        let rel = relevance();
        let team = ChatRelay {
            from: 1,
            scope: ChatScope::Team,
            text: "flank".into(),
        };
        assert_eq!(team.audience(&r).slots(&r, &rel), vec![1, 3]);
        let all = ChatRelay {
            from: 1,
            scope: ChatScope::All,
            text: "gg".into(),
        };
        assert_eq!(all.audience(&r).slots(&r, &rel), vec![0, 1, 2, 3]);
        let gone = ChatRelay {
            from: 9,
            scope: ChatScope::Team,
            text: "x".into(),
        };
        assert!(gone.audience(&r).slots(&r, &rel).is_empty());
        // A team line never reaches the other team, from any sender.
        for from in 0..4u8 {
            let m = ChatRelay {
                from,
                scope: ChatScope::Team,
                text: String::new(),
            };
            for s in m.audience(&r).slots(&r, &rel) {
                assert_eq!(r[&s].team, r[&from].team);
            }
        }
    }

    fn contains(hay: &[u8], needle: &[u8]) -> bool {
        hay.windows(needle.len()).any(|w| w == needle)
    }

    /// No client ever learns another's address: no wire type has a field
    /// for one, and no byte any client receives (snapshot, lobby, chat)
    /// carries another player's IP and port in either byte order, or their
    /// key. A byte search is a backstop to the types, not the proof.
    #[test]
    fn no_client_learns_another_players_address_or_key() {
        let r = roster();
        let rel = relevance();
        let mut per_client: BTreeMap<Slot, Vec<u8>> = BTreeMap::new();
        for (slot, (_, bytes)) in delivered(&r) {
            per_client.entry(slot).or_default().extend(bytes);
        }
        let lobby = ServerReliable::Lobby(lobby_for(&r, "NETMAP01", 1)).encode();
        let chat = ChatRelay {
            from: 2,
            scope: ChatScope::All,
            text: "hello".into(),
        };
        let chat_bytes = ServerReliable::Chat(chat.clone()).encode();
        for s in Audience::All.slots(&r, &rel) {
            per_client.get_mut(&s).unwrap().extend(&lobby);
        }
        for s in chat.audience(&r).slots(&r, &rel) {
            per_client.get_mut(&s).unwrap().extend(&chat_bytes);
        }
        for (slot, bytes) in &per_client {
            for other in r.values().filter(|p| p.slot != *slot) {
                let SocketAddr::V4(a) = other.address else {
                    unreachable!()
                };
                let ip = a.ip().octets();
                let port = a.port();
                for needle in [
                    [&ip[..], &port.to_be_bytes()[..]].concat(),
                    [&ip[..], &port.to_le_bytes()[..]].concat(),
                    ip.to_vec(),
                ] {
                    assert!(
                        !contains(bytes, &needle),
                        "slot {slot} received slot {}'s address",
                        other.slot
                    );
                }
                assert!(
                    !contains(bytes, &other.public_key[..8]),
                    "slot {slot} received a key"
                );
            }
        }
        // The lobby itself names slot, name, team, Mech and ready only.
        let ServerReliable::Lobby(l) = ServerReliable::decode(&lobby).unwrap() else {
            unreachable!()
        };
        assert_eq!(l.players.len(), 4);
        assert_eq!(l.players[2].name, "pilot2");
    }
}
