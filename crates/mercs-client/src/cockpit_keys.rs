use winit::keyboard::KeyCode;

#[derive(Debug, PartialEq, Eq)]
pub enum Shortcut {
    Objectives,
    ShutdownOverride,
    ResetPanes,
}

/// Resolve the shared keys together so an earlier match arm cannot swallow
/// objectives or Shift+F12. Toggles act once per physical press.
pub fn shortcut(key: KeyCode, shift: bool, pressed: bool, repeat: bool) -> Option<Shortcut> {
    if !pressed || repeat {
        return None;
    }
    match (key, shift) {
        (KeyCode::F12, false) => Some(Shortcut::Objectives),
        (KeyCode::KeyO, _) => Some(Shortcut::ShutdownOverride),
        (KeyCode::F12, true) => Some(Shortcut::ResetPanes),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn objectives_override_and_reset_have_distinct_bindings() {
        for (key, shift, expected) in [
            (KeyCode::KeyO, false, Shortcut::ShutdownOverride),
            (KeyCode::F12, false, Shortcut::Objectives),
            (KeyCode::KeyO, true, Shortcut::ShutdownOverride),
            (KeyCode::F12, true, Shortcut::ResetPanes),
        ] {
            assert_eq!(shortcut(key, shift, true, false), Some(expected));
            assert_eq!(shortcut(key, shift, false, false), None);
            assert_eq!(shortcut(key, shift, true, true), None);
        }
    }
}
