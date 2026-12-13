//! Every integration test of `mercs-formats`, in one binary.
//!
//! One binary rather than one per file, because on the owner's Mac every
//! newly linked executable waits about 20 seconds for a security scan before
//! it may start, and the scans run one at a time: a change under `mercs-sim`
//! relinked some 95 test binaries and queued half an hour of them. Run one
//! module with
//! `cargo test -p mercs-formats --test integration <module>:: -- --ignored`.

mod anim_corpus;
mod campaign_corpus;
mod effect_binding_corpus;
mod personnel_corpus;
