//! **A full hold crosses to a co-op player's Mechlab**: the lobby's state
//! carries the whole inventory in one record, which the player's client
//! refuses past `MAX_INVENTORY_RECORD`. The hold's capacity is set by that.

use mercs_campaign::career::DROPSHIP_CAPACITY_SLOTS;
use mercs_campaign::save::coop_inventory_bytes;
use mercs_net::coop::{CoopNotice, CoopState, MAX_INVENTORY_RECORD};

/// The most records a full hold can be, a slot each, and the few hundred a
/// salvage return or a contract's award may put over it.
#[test]
fn a_full_hold_fits_the_lobbys_state() {
    let items = usize::try_from(DROPSHIP_CAPACITY_SLOTS).unwrap() + 300;
    let bytes = coop_inventory_bytes(items);
    assert!(
        bytes <= MAX_INVENTORY_RECORD,
        "{items} items are {bytes} bytes, over {MAX_INVENTORY_RECORD}"
    );
    let state = CoopNotice::State(Box::new(CoopState {
        company: "Full".into(),
        balance: 0,
        roster: Vec::new(),
        bay: Vec::new(),
        contract: None,
        own_mech: vec![1; 2_000],
        inventory: vec![7; bytes],
        refits_open: true,
    }));
    let encoded = state.encode();
    assert!(encoded.len() < mercs_net::transport::MAX_FRAME);
    assert_eq!(CoopNotice::decode(&encoded), Ok(state));
}
