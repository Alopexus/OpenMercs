//! A bounded MercNet layout. Positions in whole metres, X/Z on the ground.
use super::{Result, check, label, parse};
use serde::Deserialize;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Arena {
    schema: u16,
    pub title: String,
    pub starts: Vec<[i32; 3]>,
    /// One rally point for free-for-all, or Alpha and Beta for base war.
    pub objectives: Vec<[i32; 2]>,
    pub scenery: Vec<Scenery>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scenery {
    pub area: String,
    pub at: [i32; 2],
}

impl Arena {
    pub fn team(&self) -> bool {
        self.objectives.len() == 2
    }
}

pub(super) fn read(target: &str, path: &str, bytes: &[u8]) -> Result<Arena> {
    check(
        target.starts_with("map.z")
            && target.len() == 8
            && target[5..]
                .bytes()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit()),
        "expected map.z followed by three lowercase letters or digits",
    )?;
    let arena: Arena = parse(path, bytes)?;
    check(
        arena.schema == 1 && label(&arena.title) && arena.title.len() <= 48,
        "invalid map schema or title",
    )?;
    check(
        matches!(
            (arena.starts.len(), arena.objectives.len()),
            (8, 1) | (2, 2)
        ) && arena.scenery.len() <= 12,
        "expected eight starts and a rally or two starts and two bases, at most twelve areas",
    )?;
    let mut zones: Vec<([i32; 2], i32)> = Vec::new();
    let mut zone = |p: [i32; 2], radius: i32| -> Result<()> {
        check(
            p.iter().all(|c| (-3000..=3000).contains(c)),
            "map coordinate outside +/-3000 m",
        )?;
        for &([x, z], r) in &zones {
            let dx: i32 = p[0] - x;
            let dz: i32 = p[1] - z;
            check(
                dx * dx + dz * dz >= (radius + r) * (radius + r),
                "map clearance zones overlap",
            )?;
        }
        zones.push((p, radius));
        Ok(())
    };
    for &[x, z, h] in &arena.starts {
        check((0..360).contains(&h), "map heading outside 0..359")?;
        zone([x, z], if arena.team() { 320 } else { 60 })?;
    }
    for &point in &arena.objectives {
        zone(point, if arena.team() { 400 } else { 40 })?;
    }
    for item in &arena.scenery {
        check(
            matches!(
                item.area.as_str(),
                "mesa1" | "mesa2" | "mesa3" | "city1" | "city2"
            ),
            "unknown map scenery",
        )?;
        zone(item.at, 500)?;
        // Keep the straight route from each start to the rally or opposing
        // base clear. Project onto the finite segment using integer arithmetic.
        for (i, &[x, z, _]) in arena.starts.iter().enumerate() {
            let [tx, tz] = arena.objectives[if arena.team() { 1 - i } else { 0 }];
            let (dx, dz) = (i64::from(tx - x), i64::from(tz - z));
            let (ax, az) = (i64::from(item.at[0] - x), i64::from(item.at[1] - z));
            let dot = ax * dx + az * dz;
            let len = dx * dx + dz * dz;
            if dot > 0 && dot < len {
                check(
                    (ax * dz - az * dx).pow(2) >= 540 * 540 * len,
                    "scenery blocks map route",
                )?;
            }
        }
    }
    Ok(arena)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn map_package_pins_gameplay() {
        use crate::{Package, Resolved};
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../tools/addons/samples/crosswind");
        let package = Package::open(&path).unwrap();
        let id = package.identity().clone();
        let profile = Resolved::resolve(vec![package]).unwrap();
        assert_eq!(profile.maps().len(), 2);
        assert!(profile.maps()["ZCWT"].team());
        assert!(!profile.maps()["ZCWF"].team());
        assert_ne!(profile.gameplay_digest(), [0; 32]);
        assert!(profile.pin().unwrap().contains(&id.digest));
    }

    #[test]
    fn arena_rejects_bad_routes_and_references() {
        let sample = include_bytes!("../../../tools/addons/samples/crosswind/team.json");
        let valid = |v: &serde_json::Value| {
            read("map.zcwt", "layout.json", &serde_json::to_vec(v).unwrap()).is_ok()
        };
        let source: serde_json::Value = serde_json::from_slice(sample).unwrap();
        assert!(valid(&source));
        for (key, value) in [
            ("starts", serde_json::json!([[0, 0, 0], [10, 10, 20]])),
            ("starts", serde_json::json!([[0, 0, 0]])),
            ("starts", serde_json::json!([[0, 0, 360], [800, 0, 90]])),
            ("scenery", serde_json::json!([{"area":"mesa1","at":[0,0]}])),
            ("scenery", serde_json::json!([{"area":"../","at":[0,1000]}])),
            ("objectives", serde_json::json!([[i32::MIN, 0], [0, 0]])),
        ] {
            let mut v = source.clone();
            v[key] = value;
            assert!(!valid(&v), "{v}");
        }
        assert!(read("map.fre2", "map.json", sample).is_err());
    }
}
