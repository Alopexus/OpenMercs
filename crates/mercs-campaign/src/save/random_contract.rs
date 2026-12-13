use super::{Body, Cursor, SaveError};
use crate::random_contract::Generated;
use std::collections::BTreeMap;

pub(super) fn write(body: &mut Body, generated: Option<&Generated>) {
    body.bool(generated.is_some());
    let Some(g) = generated else {
        return;
    };
    body.u32(g.seed);
    body.i32(g.year);
    body.str(&g.faction);
    body.str(&g.briefing);
    body.u32(g.resources.len() as u32);
    for (name, bytes) in &g.resources {
        body.str(name);
        body.u32(bytes.len() as u32);
        body.bytes.extend_from_slice(bytes);
    }
}
pub(super) fn read(cursor: &mut Cursor<'_>) -> Result<Option<Generated>, SaveError> {
    if !cursor.bool("generated mission present")? {
        return Ok(None);
    }
    let seed = cursor.u32("mission seed")?;
    let year = cursor.i32("mission year")?;
    if year < 3044 {
        return Err(cursor.invalid("mission year"));
    }
    let faction = cursor.str("mission faction")?;
    let briefing = cursor.str("mission briefing")?;
    let count = cursor.u32("mission resource count")?;
    if count > 64 {
        return Err(cursor.invalid("mission resource count"));
    }
    let mut resources = BTreeMap::new();
    let mut total = 0;
    for _ in 0..count {
        let name = cursor.str("mission resource name")?;
        if name.is_empty()
            || name.len() > 32
            || !name
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
        {
            return Err(cursor.invalid("mission resource name"));
        }
        let size = cursor.u32("mission resource size")? as usize;
        total += size;
        if total > 16 * 1024 * 1024 {
            return Err(cursor.invalid("mission resource size"));
        }
        let bytes = cursor.take(size, "mission resource")?.to_vec();
        mercs_formats::bwd::parse(&bytes).map_err(|_| cursor.invalid("mission BWD"))?;
        if resources.insert(name, bytes).is_some() {
            return Err(cursor.invalid("duplicate mission resource"));
        }
    }
    if resources.is_empty() {
        return Err(cursor.invalid("empty generated mission"));
    }
    Ok(Some(Generated {
        seed,
        year,
        faction,
        briefing,
        resources,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sample() -> Generated {
        Generated {
            seed: 7,
            year: 3044,
            faction: "SYN".into(),
            briefing: "Test".into(),
            resources: BTreeMap::from([(
                "ran1scn1".into(),
                vec![b'B', b'W', b'D', 0, 12, 0, 0, 0, 0, 0, 0, 0],
            )]),
        }
    }
    fn decode(bytes: &[u8]) -> Result<Option<Generated>, SaveError> {
        read(&mut Cursor {
            chunk: "CONT",
            bytes,
            at: 0,
        })
    }
    #[test]
    fn snapshots_round_trip_and_truncations_are_refused() {
        let g = sample();
        let mut body = Body { bytes: Vec::new() };
        write(&mut body, Some(&g));
        assert_eq!(decode(&body.bytes).unwrap(), Some(g));
        for size in 0..body.bytes.len() {
            assert!(decode(&body.bytes[..size]).is_err(), "prefix {size}");
        }
    }
    #[test]
    fn duplicate_resources_and_excessive_counts_are_refused() {
        let mut body = Body { bytes: Vec::new() };
        write(&mut body, Some(&sample()));
        // presence, seed, year, faction and briefing strings precede count.
        let count_at = 1 + 4 + 4 + 4 + 3 + 4 + 4;
        let resource = body.bytes[count_at + 4..].to_vec();
        body.bytes[count_at..count_at + 4].copy_from_slice(&2_u32.to_le_bytes());
        body.bytes.extend(resource);
        assert!(matches!(
            decode(&body.bytes),
            Err(SaveError::Invalid {
                field: "duplicate mission resource",
                ..
            })
        ));
        body.bytes[count_at..count_at + 4].copy_from_slice(&65_u32.to_le_bytes());
        assert!(matches!(
            decode(&body.bytes),
            Err(SaveError::Invalid {
                field: "mission resource count",
                ..
            })
        ));
    }
    #[test]
    fn malformed_resources_and_unsafe_names_are_refused() {
        let g = sample();
        for name in ["../scene", "UPPER", "", "a/b"] {
            let mut invalid = g.clone();
            invalid.resources = BTreeMap::from([(name.into(), vec![0; 12])]);
            let mut body = Body { bytes: Vec::new() };
            write(&mut body, Some(&invalid));
            assert!(decode(&body.bytes).is_err());
        }
        let mut invalid = g;
        invalid.resources.get_mut("ran1scn1").unwrap()[4] = 255;
        let mut body = Body { bytes: Vec::new() };
        write(&mut body, Some(&invalid));
        assert!(decode(&body.bytes).is_err());
    }
}
