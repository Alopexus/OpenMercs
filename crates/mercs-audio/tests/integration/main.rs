//! Every integration test of `mercs-audio`, in one binary.
//!
//! One binary rather than one per file, because on the owner's Mac every
//! newly linked executable waits about 20 seconds for a security scan before
//! it may start, and the scans run one at a time: a change under `mercs-sim`
//! relinked some 95 test binaries and queued half an hour of them. Run one
//! module with
//! `cargo test -p mercs-audio --test integration <module>:: -- --ignored`.

mod archive_stream;
mod sound_stats;
