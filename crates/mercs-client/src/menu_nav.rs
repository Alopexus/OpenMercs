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
}
