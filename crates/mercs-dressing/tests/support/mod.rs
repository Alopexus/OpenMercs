//! Native fingerprints for the generator's platform math (see rng.rs).
//! Keep the original Windows baselines. The GNU/Linux x86-64 baselines
//! were measured separately on Ubuntu 24.04 with glibc 2.39: identical
//! mesh topology and texture bytes, but differences in floating-point
//! attributes, including the nested burnt-forest snag's morph targets.
//! Compare exactly one hash per target, never a list of acceptable hashes.

pub const fn native(windows: &'static str, linux_gnu: &'static str) -> &'static str {
    if cfg!(all(
        target_os = "linux",
        target_env = "gnu",
        target_arch = "x86_64"
    )) {
        linux_gnu
    } else {
        windows
    }
}
