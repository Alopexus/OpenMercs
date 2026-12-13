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
}
