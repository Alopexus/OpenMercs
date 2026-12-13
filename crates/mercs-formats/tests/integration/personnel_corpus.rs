//! The authored personnel reader against the shipped corpus.
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" cargo test -p mercs-formats --test integration personnel_corpus:: -- --ignored
//! ```
//!
//! The metadata census in `docs/behavior/campaign-personnel.md` counts 33
//! `PILT` and 10 `TECH` chunks across the archive; every one of the resources
//! carrying them declares a size that covers its description too, which is
//! why the reader takes the fixed extent.

use mercs_formats::personnel::{self, PersonnelFamily};
use mercs_formats::prj_directory;

fn archive() -> Vec<u8> {
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ is not set; point it at an archive");
    match std::fs::read(&path) {
        Ok(bytes) => bytes,
        Err(error) => panic!("MERCS_PRJ is set to {path:?} but could not be read: {error}"),
    }
}

#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn every_authored_personnel_resource_parses_with_its_description() {
    let bytes = archive();
    let group = prj_directory::parse_group(&bytes, "BWD").expect("BWD group should parse");
    let (mut crew, mut support, mut described) = (0, 0, 0);
    for entry in &group.resources {
        let content = prj_directory::resource_content(&bytes, entry).expect("content");
        // A personnel resource opens with the group's own head and its REV
        // and DTBL chunks before the record, like a campaign definition.
        if content.len() < 12 {
            continue;
        }
        let total = u32::from_le_bytes([content[4], content[5], content[6], content[7]]) as usize;
        let Some(chunks) = content.get(12..total.min(content.len())) else {
            continue;
        };
        if !chunks.windows(4).any(|w| w == b"PILT" || w == b"TECH") {
            continue;
        }
        let resource = personnel::parse_authored(chunks)
            .unwrap_or_else(|error| panic!("resource {} should parse: {error}", entry.id));
        for record in &resource.records {
            match record.family {
                PersonnelFamily::A => crew += 1,
                PersonnelFamily::B => support += 1,
            }
            if record.description.is_some() {
                described += 1;
            }
        }
    }
    assert_eq!((crew, support), (33, 10));
    assert_eq!(described, 43, "every shipped record carries a description");
}
