//! Company location and service access, independent of menus and individual flights.
//! Evidence and migration: docs/behavior/campaign-deployment.md.
use crate::career::{Contract, Identity, Mode};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Deployment {
    /// Monotonic within this career; successor definitions retain this identity.
    pub serial: u32,
    /// The definition at departure, not the current successor mission.
    pub root: Option<String>,
    /// Settlement has already happened; progression remains to be acknowledged.
    pub result: Option<bool>,
    /// Which Mechs flew, for the pilot records when resuming a settled
    /// result. The linear reset keeps lab-committed Mechs, not these.
    pub launched: Vec<Identity>,
}
impl Deployment {
    pub fn is_deployed(&self) -> bool {
        self.root.is_some()
    }
    pub fn depart(&mut self, definition: String) -> Option<()> {
        if self.is_deployed() {
            return None;
        }
        self.serial = self.serial.checked_add(1)?;
        self.root = Some(definition);
        self.result = None;
        self.launched.clear();
        Some(())
    }
    pub fn dock(&mut self) {
        self.root = None;
        self.result = None;
        self.launched.clear();
    }
    /// Old closed-board saves cannot distinguish preflight from an intermediate
    /// mission. Keep them committed; never infer another settlement from success.
    pub fn migrate(contract: Option<&Contract>, pending_salvage: bool) -> Self {
        let Some(c) = contract else {
            return Self::default();
        };
        if c.board_open && !c.mission_pending && !pending_salvage {
            return Self::default();
        }
        Self {
            serial: 1,
            root: Some(c.definition.clone()),
            result: pending_salvage.then_some(c.last_mission_success),
            launched: vec![],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Service {
    EquipmentMarket,
    MechMarket,
    Hire,
    Release,
    Assignment,
    Support,
    Customise,
    Repair,
}
pub const PORT_ONLY: &str =
    "This service is available at Starport, after the contract is resolved.";
pub const LAB_PORT_ONLY: &str =
    "Customisation requires Starport in Commander mode. Repairs remain available.";
/// [`LAB_PORT_ONLY`] where the lab still sets weapon groups and fire modes.
pub const LAB_GROUPS_ONLY: &str =
    "Customisation requires Starport. Weapon groups and repairs remain available.";

/// Phase restriction only. Existing mode, stock and affordability checks still
/// apply at their original transaction boundary, with their original arithmetic.
pub fn refusal(mode: Mode, deployment: &Deployment, service: Service) -> Option<&'static str> {
    if !deployment.is_deployed() {
        return None;
    }
    match service {
        Service::EquipmentMarket | Service::MechMarket | Service::Hire | Service::Release => {
            Some(PORT_ONLY)
        }
        Service::Customise if mode == Mode::MercenaryCommander => Some(LAB_PORT_ONLY),
        _ => None,
    }
}
