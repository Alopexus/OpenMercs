//! Presentation only. Navigation/permission decisions remain in the shell.
#[derive(Default)]
pub struct Fade {
    pub opacity: f32,
}
impl Fade {
    /// Wait at black for loading. New requests replace the destination, not the
    /// fade clock; returning to the current room reverses smoothly.
    pub fn step(&mut self, dt: f32, different: bool, ready: bool, immediate: bool) -> bool {
        let step = if immediate {
            1.
        } else {
            dt.clamp(0., 0.1) / 0.24
        };
        if different {
            self.opacity = (self.opacity + step).min(1.);
            ready && self.opacity >= 1.
        } else {
            self.opacity = (self.opacity - step).max(0.);
            false
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn wait_at_black_coalesce_and_reverse_without_a_second_tween() {
        let mut f = Fade::default();
        for _ in 0..8 {
            assert!(!f.step(0.05, true, false, false));
        }
        assert_eq!(f.opacity, 1.);
        assert!(f.step(0.05, true, true, false));
        f.step(0.05, false, true, false);
        let fading_in = f.opacity;
        f.step(0.02, true, false, false);
        assert!(f.opacity > fading_in);
        f.step(0.05, false, false, false);
        assert!(f.opacity < 1.);
        assert!(f.step(0., true, true, true));
        f.step(0., false, true, true);
        assert_eq!(f.opacity, 0.);
    }
}
