use super::*;
use serde_json::{Value, json};
use std::path::PathBuf;
fn sample(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tools/addons/samples")
        .join(name)
}
fn source(name: &str) -> Files {
    archive::source(&sample(name)).unwrap()
}
fn edit(files: &mut Files, f: impl FnOnce(&mut Value)) {
    let mut m: Value = serde_json::from_slice(&files[MANIFEST]).unwrap();
    f(&mut m);
    files.insert(MANIFEST.into(), serde_json::to_vec(&m).unwrap());
}
fn variant(name: &str, needs: Option<&str>) -> Package {
    let mut files = source("aurora");
    edit(&mut files, |m| {
        m["id"] = json!(name);
        if let Some(dep) = needs {
            m["dependencies"] = json!([{"id":dep,"version":"^1"}]);
        }
    });
    Package::validate(files).unwrap()
}
/// The engine is the add-on compatibility line, not the release: the first
/// Community Preview's SDK pinned its add-ons and samples to `=1.0.0`, and
/// a later 1.0.x release still opens them.
#[test]
fn the_engine_is_the_addon_line_not_the_release() {
    assert_eq!(ENGINE, "1.0.0");
    for name in ["aurora", "crosswind", "wordmark"] {
        assert!(Package::validate(source(name)).is_ok(), "{name}");
    }
}
#[test]
fn dependency_order_overrides_requested_priority() {
    let r = Resolved::resolve(vec![
        variant("org.b", Some("org.a")),
        variant("org.a", None),
    ])
    .unwrap();
    assert_eq!(r.gameplay_summary(), "org.a@1.0.0,org.b@1.0.0");
    assert_eq!(r.winners["mech.tint"], "org.b");
    let reversed = Resolved::resolve(vec![variant("org.b", None), variant("org.a", None)]).unwrap();
    assert_eq!(reversed.winners["mech.tint"], "org.a");
    assert_ne!(
        reversed.digest(),
        Resolved::resolve(vec![variant("org.a", None), variant("org.b", None)])
            .unwrap()
            .digest()
    );
}
#[test]
fn missing_dependency_cycle_conflict_and_wrong_version_are_refused() {
    assert!(Resolved::resolve(vec![variant("org.a", Some("org.b"))]).is_err());
    assert!(
        Resolved::resolve(vec![
            variant("org.a", Some("org.b")),
            variant("org.b", Some("org.a"))
        ])
        .is_err()
    );
    assert!(Resolved::resolve(vec![variant("org.a", None), variant("org.a", None)]).is_err());
    for change in [
        json!({"conflicts":["org.b"]}),
        json!({"dependencies":[{"id":"org.b","version":"^2"}]}),
    ] {
        let mut files = source("aurora");
        edit(&mut files, |m| {
            m.as_object_mut()
                .unwrap()
                .extend(change.as_object().unwrap().clone())
        });
        assert!(
            Resolved::resolve(vec![
                Package::validate(files).unwrap(),
                variant("org.b", None)
            ])
            .is_err()
        );
    }
}
#[test]
fn package_identity_normalizes_manifest_and_preserves_payload_bytes() {
    let mut files = source("aurora");
    let before = Package::validate(files.clone()).unwrap();
    edit(&mut files, |m| {
        m["entries"].as_array_mut().unwrap().reverse()
    });
    assert_eq!(
        before.identity,
        Package::validate(files.clone()).unwrap().identity
    );
    files.get_mut("blue.json").unwrap().push(b' ');
    assert!(Package::validate(files).unwrap_err().contains("SHA-256"));
}
#[test]
fn unknown_fields_invalid_names_self_classification_and_schema_fail() {
    for change in [
        json!({"class":"cosmetic"}),
        json!({"schema":2}),
        json!({"api":"^2"}),
        json!({"engine":"=1.0.0-rc.1"}),
        json!({"id":"Foo.Bar"}),
        json!({"id":"con.test"}),
        json!({"capabilities":["plugin"]}),
    ] {
        let mut files = source("aurora");
        edit(&mut files, |m| {
            m.as_object_mut()
                .unwrap()
                .extend(change.as_object().unwrap().clone())
        });
        assert!(Package::validate(files).is_err());
    }
    let mut files = source("aurora");
    edit(&mut files, |m| m["entries"][0]["override"] = json!(true));
    assert!(Package::validate(files).unwrap_err().contains("line"));
}
#[test]
fn bad_payloads_with_correct_hashes_are_rejected() {
    for (name, path, bytes) in [
        ("aurora", "blue.json", br#"{"rgb":[1,2,3]}"#.as_slice()),
        ("chirp", "rise.wav", b"bad"),
        (
            "endurance",
            "rules.json",
            br#"{"schema":1,"description":"x","durability_percent":301}"#,
        ),
    ] {
        let mut files = source(name);
        files.insert(path.into(), bytes.into());
        edit(&mut files, |m| {
            m["entries"][0]["sha256"] = json!(sha(bytes))
        });
        assert!(Package::validate(files).is_err());
    }
    let mut bytes = source("chirp").remove("rise.wav").unwrap();
    for pos in [0, 4, 16, 20, 22, 24, 28, 32, 34, 40] {
        bytes[pos] ^= 1;
        assert!(wav(&bytes).is_err());
        bytes[pos] ^= 1;
    }
}
#[test]
fn paths_must_be_portable() {
    for name in [
        "",
        "../a",
        "a//b",
        "c:/a",
        r"x\y",
        "/abs",
        "a.",
        ".hidden",
        "a/B",
        "ö",
        "x/nul.json",
        "com1.bin",
        "a:b",
        "x/./y",
    ] {
        assert!(archive::safe_name(name).is_err(), "{name}");
    }
}
#[test]
fn independent_samples_resolve_and_vanilla_stays_empty() {
    let r = Resolved::resolve(
        ["aurora", "chirp", "endurance"]
            .map(|s| Package::open(&sample(s)).unwrap())
            .into(),
    )
    .unwrap();
    assert_eq!(r.durability_scale(), Some(2.0));
    assert_eq!(r.tint("mech.tint"), Some([145, 190, 255]));
    assert_eq!(r.tint("world.tint"), Some([255, 199, 110]));
    assert_eq!(r.sound("reactor_cold_start_own").unwrap().len(), 11068);
    assert_eq!(r.sound("reactor_cold_start"), None);
    assert_eq!(Resolved::default().gameplay_digest(), [0; 32]);
    assert!(Resolved::default().pin().is_none());
}
#[test]
fn zip_round_trip_checks_headers_crc_links_and_truncation() {
    let files = source("aurora");
    let zip = archive::pack(&files);
    assert_eq!(archive::unzip(&zip).unwrap(), files);
    for n in 0..zip.len() {
        assert!(archive::unzip(&zip[..n]).is_err());
    }
    let central = zip.windows(4).position(|s| s == b"PK\x01\x02").unwrap();
    for pos in [0, 8, 30, 43, central + 38 + 3, central + 42] {
        let mut bytes = zip.clone();
        bytes[pos] ^= if pos == central + 41 { 0xa0 } else { 1 };
        assert!(archive::unzip(&bytes).is_err(), "{pos}");
    }
}
#[test]
fn lifecycles_are_atomic_and_saves_are_isolated() {
    let root = std::env::temp_dir().join(format!(
        "mercs-store-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&root).unwrap();
    let store = Store::new(&root).unwrap();
    let a = store.enable("test", &sample("aurora")).unwrap();
    let saves = a.save_root(&root).unwrap();
    assert_ne!(saves, root);
    assert_eq!(Resolved::default().save_root(&root).unwrap(), root);
    assert!(
        store
            .activate("test", &[sample("aurora"), sample("aurora")])
            .is_err()
    );
    assert_eq!(store.load("test").unwrap().pin(), a.pin());
    let b = store.enable("test", &sample("chirp")).unwrap();
    assert_ne!(b.save_root(&root).unwrap(), saves);
    let key = &b.packages[1].digest;
    assert!(store.remove(key).is_err());
    fs::write(root.join(format!("{key}.zip")), b"corrupt").unwrap();
    assert!(store.load("test").is_err());
    assert_eq!(store.rollback("test").unwrap().pin(), a.pin());
    assert!(store.load("../bad").is_err());
    assert!(store.load("other").unwrap().pin().is_none());
    assert!(
        store
            .disable("test", "studio.example.aurora")
            .unwrap()
            .pin()
            .is_none()
    );
    assert!(store.remove(&a.packages[0].digest).is_err());
    store.forget_previous("test").unwrap();
    store.remove(&a.packages[0].digest).unwrap();
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn only_the_standalone_title_is_exempt_online() {
    let title = || Package::open(&sample("wordmark")).unwrap();
    let audio = || Package::open(&sample("chirp")).unwrap();
    let cosmetic = Resolved::resolve(vec![title()]).unwrap();
    assert_eq!(cosmetic.gameplay_digest(), [0; 32]);
    assert_eq!(cosmetic.tint("title.tint"), Some([153, 219, 255]));
    assert!(cosmetic.pin().is_none());
    let mixed = Resolved::resolve(vec![title(), audio()]).unwrap();
    let plain = Resolved::resolve(vec![audio()]).unwrap();
    assert_eq!(plain.pin(), mixed.pin());
    assert_ne!(plain.gameplay_digest(), [0; 32]);
    let required = Resolved::resolve(vec![
        title(),
        variant("org.needs", Some("studio.example.wordmark")),
    ])
    .unwrap();
    assert!(
        required
            .gameplay_summary()
            .contains("studio.example.wordmark@")
    );
}

#[test]
fn variant_identity_and_safety_limits_are_checked_before_activation() {
    let original = source("keel");
    let package = || Package::validate(original.clone()).unwrap();
    let profile = Resolved::resolve(vec![package()]).unwrap();
    assert_eq!(profile.variant("TBRZKEEL").unwrap().title(), "Keel");
    assert!(profile.pin().is_some());
    assert_eq!(
        profile.winners["mech.variant.tbrzkeel"],
        "studio.example.keel"
    );
    let mut other = original.clone();
    edit(&mut other, |m| m["id"] = json!("org.other"));
    assert!(
        Resolved::resolve(vec![package(), Package::validate(other).unwrap()])
            .unwrap_err()
            .contains("both define")
    );
    for patch in [
        json!({"schema":2}),
        json!({"code":"../x"}),
        json!({"code":"ABC1"}),
        json!({"base":"tbrzkeel"}),
        json!({"title":""}),
        json!({"rear_shift":[0,0,0]}),
        json!({"rear_shift":[1,-4,1]}),
        json!({"rear_shift":[4,1,1]}),
        json!({"rear_shift":[1,2]}),
        json!({"tonnage":100}),
    ] {
        let mut files = original.clone();
        let mut data: Value = serde_json::from_slice(&files["variant.json"]).unwrap();
        data.as_object_mut()
            .unwrap()
            .extend(patch.as_object().unwrap().clone());
        let bytes = serde_json::to_vec(&data).unwrap();
        edit(&mut files, |m| {
            m["entries"][0]["sha256"] = json!(sha(&bytes))
        });
        files.insert("variant.json".into(), bytes);
        assert!(
            Package::validate(files)
                .err()
                .unwrap()
                .contains("variant.json"),
            "{patch}"
        );
    }
}
