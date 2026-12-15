use super::*;
use crate::records::{CareerRecords, Dispatch, Founding, PilotRecord, PilotStats};

pub(super) fn write(records: &CareerRecords) -> Vec<u8> {
    let mut b = Body::default();
    b.u16(1);
    b.bool(records.from_founding);
    b.bool(records.founding.is_some());
    if let Some(f) = &records.founding {
        b.str(&f.definition);
        b.i32(f.year);
        b.option_str(f.place.as_deref());
        b.option_str(f.date.as_deref());
    }
    b.u32(records.missions_flown);
    b.u32(records.contracts_completed);
    b.u64(records.repairs_charged as u64);
    b.u32(
        records
            .pilots
            .len()
            .try_into()
            .expect("pilot record count fits u32"),
    );
    for p in &records.pilots {
        b.i32(p.identity);
        b.str(&p.name);
        for value in [
            p.stats.missions_flown,
            p.stats.kills,
            p.stats.ejections,
            p.stats.kill_reports,
            p.stats.ejection_reports,
        ] {
            b.u32(value);
        }
        b.u64(p.stats.repairs_charged as u64);
    }
    b.u32(
        records
            .dispatches
            .len()
            .try_into()
            .expect("dispatch count fits u32"),
    );
    for d in &records.dispatches {
        b.str(&d.definition);
        b.i32(d.campaign_year);
        b.str(&d.faction);
        b.str(&d.news);
        b.str(&d.body);
        b.bool(d.read);
    }
    b.bytes
}

fn count(c: &mut Cursor<'_>, name: &'static str, minimum: usize) -> Result<u32, SaveError> {
    let n = c.u32(name)?;
    if n as usize > (c.bytes.len() - c.at) / minimum {
        return Err(c.invalid(name));
    }
    Ok(n)
}

pub(super) fn read(bytes: &[u8]) -> Result<CareerRecords, SaveError> {
    let mut c = Cursor {
        chunk: "HIST",
        bytes,
        at: 0,
    };
    if c.version(1)? != 1 {
        return Err(c.invalid("version"));
    }
    let from_founding = c.bool("history coverage")?;
    let founding = if c.bool("founding present")? {
        Some(Founding {
            definition: c.str("founding definition")?,
            year: c.i32("founding year")?,
            place: c.option_str("founding place")?,
            date: c.option_str("founding date")?,
        })
    } else {
        None
    };
    let mut r = CareerRecords {
        from_founding,
        founding,
        missions_flown: c.u32("company missions")?,
        contracts_completed: c.u32("company contracts")?,
        repairs_charged: c.u64("company repairs")? as i64,
        ..Default::default()
    };
    let mut ids = std::collections::BTreeSet::new();
    for _ in 0..count(&mut c, "pilot count", 36)? {
        let identity = c.i32("pilot identity")?;
        if identity < 0 || !ids.insert(identity) {
            return Err(c.invalid("pilot identity"));
        }
        let name = c.str("pilot name")?;
        let stats = PilotStats {
            missions_flown: c.u32("pilot missions")?,
            kills: c.u32("pilot kills")?,
            ejections: c.u32("pilot ejections")?,
            kill_reports: c.u32("kill reports")?,
            ejection_reports: c.u32("ejection reports")?,
            repairs_charged: c.u64("pilot repairs")? as i64,
        };
        if stats.kill_reports > stats.missions_flown
            || stats.ejection_reports > stats.missions_flown
            || stats.ejections > stats.ejection_reports
        {
            return Err(c.invalid("pilot observations"));
        }
        r.pilots.push(PilotRecord {
            identity,
            name,
            stats,
        });
    }
    for _ in 0..count(&mut c, "dispatch count", 21)? {
        r.dispatches.extend(
            Dispatch {
                definition: c.str("dispatch definition")?,
                campaign_year: c.i32("dispatch year")?,
                faction: c.str("dispatch faction")?,
                news: c.str("dispatch news")?,
                body: c.str("dispatch body")?,
                read: c.bool("dispatch read")?,
            }
            .cleaned(),
        );
    }
    if c.at != bytes.len() {
        return Err(c.invalid("trailing bytes"));
    }
    Ok(r)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn example() -> CareerRecords {
        CareerRecords {
            from_founding: true,
            founding: Some(Founding {
                definition: "START".into(),
                year: 3044,
                place: Some("Test world".into()),
                date: Some("4 May 3044".into()),
            }),
            missions_flown: 7,
            contracts_completed: 2,
            repairs_charged: i64::from(i32::MAX) + 20,
            pilots: vec![PilotRecord {
                identity: 9,
                name: "Pilot Ω".into(),
                stats: PilotStats {
                    missions_flown: 7,
                    kills: 11,
                    ejections: 1,
                    kill_reports: 7,
                    ejection_reports: 7,
                    repairs_charged: 3200,
                },
            }],
            dispatches: vec![Dispatch {
                definition: "START".into(),
                campaign_year: 3044,
                faction: "Test".into(),
                news: "First line\nSecond line".into(),
                body: "Pilot Ω".into(),
                read: true,
            }],
        }
    }

    #[test]
    fn old_dispatch_history_keeps_real_text_order_and_read_flags() {
        let mut r = example();
        let first = r.dispatches[0].clone();
        let mut next = first.clone();
        next.definition = "MCC1CAM1".into();
        next.news =
            "How are you reading this? I shouldn't be read! Ack!!! I'm a bug!! Bzzzz.".into();
        next.read = false;
        r.dispatches.push(Dispatch {
            definition: "LUT2CAM1".into(),
            body: String::new(),
            ..next.clone()
        });
        r.dispatches.push(next.clone());
        let cleaned = read(&write(&r)).unwrap();
        next.news.clear();
        assert_eq!(cleaned.dispatches, [first, next]);
        assert_eq!(read(&write(&cleaned)).unwrap(), cleaned);
    }

    #[test]
    fn history_round_trips_long_totals_unicode_and_read_marks() {
        let r = example();
        assert_eq!(read(&write(&r)).unwrap(), r);
        let mut file = SaveFile::new(
            Career::new(
                crate::career::Mode::MercenaryCommander,
                "slot",
                "unit",
                "pilot",
                1,
            ),
            Ruleset::default(),
            None,
        );
        file.career.records = r;
        file.unknown.push(Chunk {
            tag: *b"MODX",
            body: vec![1, 5, 9],
        });
        let bytes = encode(&file);
        assert_eq!(decode(&bytes).unwrap(), file);
        assert_eq!(encode(&decode(&bytes).unwrap()), bytes);
    }

    #[test]
    fn truncated_invalid_duplicate_and_future_history_are_refused() {
        let bytes = write(&example());
        for len in 0..bytes.len() {
            assert!(read(&bytes[..len]).is_err(), "prefix {len}");
        }
        let mut future = bytes.clone();
        future[..2].copy_from_slice(&2u16.to_le_bytes());
        assert!(matches!(read(&future), Err(SaveError::NewerChunk { .. })));
        let mut invalid = bytes.clone();
        invalid[2] = 2;
        assert!(read(&invalid).is_err());
        let mut zero = bytes.clone();
        zero[..2].fill(0);
        assert!(read(&zero).is_err());
        let mut trailing = bytes.clone();
        trailing.push(0);
        assert!(read(&trailing).is_err());
        let mut dup = example();
        dup.pilots.push(dup.pilots[0].clone());
        assert!(read(&write(&dup)).is_err());
        let mut bad = example();
        bad.pilots[0].stats.ejection_reports = 8;
        assert!(read(&write(&bad)).is_err());
        let mut huge = write(&CareerRecords::default());
        huge[20..24].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(
            read(&huge).is_err(),
            "count cannot allocate beyond remaining bytes"
        );
        let file = SaveFile::new(
            Career::new(crate::career::Mode::Mercenary, "s", "u", "p", 0),
            Ruleset::default(),
            None,
        );
        let mut duplicate = encode(&file);
        push_chunk(&mut duplicate, TAG_HISTORY, &write(&file.career.records));
        assert!(
            matches!(decode(&duplicate), Err(SaveError::Invalid { chunk, .. }) if chunk == "HIST")
        );
    }

    #[test]
    fn old_saves_seed_current_dispatch_without_inventing_totals_and_v3_requires_history() {
        let mut file = super::super::tests::fixture();
        file.contract.as_mut().unwrap().body_text = "Dear \\p, welcome".into();
        let bytes = encode(&file);
        for version in [1u32, 2, 3] {
            let mut old = vec![];
            let mut at = 0;
            while at < bytes.len() {
                let tag: [u8; 4] = bytes[at..at + 4].try_into().unwrap();
                let len = u32::from_le_bytes(bytes[at + 4..at + 8].try_into().unwrap()) as usize;
                let mut body = bytes[at + 8..at + 8 + len].to_vec();
                if tag == TAG_HEAD {
                    body[2..6].copy_from_slice(&version.to_le_bytes());
                }
                if tag != TAG_HISTORY && !(version == 1 && tag == TAG_DEPLOYMENT) {
                    push_chunk(&mut old, tag, &body);
                }
                at += 8 + len;
            }
            if version == 3 {
                assert_eq!(decode(&old), Err(SaveError::MissingChunk("HIST")));
                continue;
            }
            let migrated = decode(&old).unwrap();
            let r = &migrated.career.records;
            assert!(!r.from_founding && r.founding.is_none());
            assert_eq!(
                (r.missions_flown, r.contracts_completed, r.repairs_charged),
                (0, 0, 0)
            );
            assert!(r.pilots.is_empty());
            assert_eq!(r.dispatches.len(), 1);
            assert!(
                r.dispatches[0]
                    .body
                    .contains(&file.career.player().unwrap().name)
            );
            assert_eq!(decode(&encode(&migrated)).unwrap(), migrated);
        }
    }
}
