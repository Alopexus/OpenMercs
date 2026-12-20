/// One step through a menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuNav {
    Up,
    Down,
    Left,
    Right,
    /// A / ✕.
    Accept,
    /// B / ○.
    Back,
    /// Menu / Options.
    Menu,
    /// LT / L2 in the shell: the ring to the screen's panel before
    /// (`ui::pad_panel`). Nothing elsewhere.
    PreviousPanel,
    /// RT / R2 in the shell: the ring to the screen's next panel.
    NextPanel,
    /// LB / L1 in the shell: the Mechlab's section before. Named for the
    /// button, as `Menu` is: what it does is the screen's (the Mechlab's
    /// buttons, ADR 0302). Nothing elsewhere.
    LeftBumper,
    /// RB / R1 in the shell: the Mechlab's next section.
    RightBumper,
    /// X / Square in the shell: the Mechlab strips the ringed fitted part.
    West,
    /// Y / Triangle in the shell: the Mechlab fits the ringed inventory row
    /// into the selected section.
    North,
    /// View / Create in the shell: the Mechlab's DISCARD & RETURN, or a
    /// working copy's CANCEL; each asks first when there is work to lose.
    View,
}
