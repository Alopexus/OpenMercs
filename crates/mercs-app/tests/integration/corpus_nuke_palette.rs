//! The nuke's flash palette against every base it can flash from, over the
//! whole archive: the corpus measurement the GPU plan's section 4.11 asked
//! for before the flash could become an analytic transform.
//!
//! **Ignored by default.** It needs the original `MW2.PRJ`:
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" cargo test -p mercs-app --test integration corpus_nuke_palette:: -- --ignored --nocapture
//! ```
//!
//! The question: over every scene that authors a `PALG`, is the nuke slot's
//! entry a *uniform function of the base slot's entry* — a white-out, a
//! per-channel ramp, a mix towards one colour — so that a true-colour frame
//! could be flashed by arithmetic on each pixel's colour with no read-back
//! table? It is uniform only if two base entries of one colour, wherever
//! they occur, always meet the same nuke colour. Anything else keeps the
//! lookup pass, and this test records which.
//!
//! **The answer, measured 2026-09-08: a white-out with a reserved exception,
//! and not uniform.** The nuke table is one `PAL`, identifier 101, in all 68
//! scenes: white at every index but 240 through 254, which hold a
//! fifteen-step grey ramp, `0, 4, 8, 13, … 59` in six bits, and every base
//! table — slots 0, 4 and 8, 22 distinct tables — holds the same ramp at the
//! same indices, unchanged by the flash. Those fifteen greys also occur
//! below index 240 in the bases (black at eleven other indices per scene on
//! average, the rest at a few), where the flash whites them out. So the
//! nuke's flash is *white, unless the pixel's index is in the reserved
//! ramp* — a rule on the index, which a true-colour pixel does not carry.
//! Every other base colour, 1,735 of the 1,750 distinct ones under slot 0,
//! meets white and nothing else. The lookup pass stays; the assertions
//! below hold the measurement.

use std::collections::{BTreeMap, BTreeSet};

use crate::common::archive;
use mercs_app::palette_flash::{self, NEUTRAL_SLOT, NUKE_SLOT};
use mercs_assets::mission_runtime as assembly;

/// The slots the day clock makes a base: the stage table's `0`, `4` and `8`.
const BASES: [usize; 3] = [0, 4, 8];

/// One channel's relation: for each six-bit base value, the nuke values it
/// meets, with how often.
type ChannelRelation = BTreeMap<u8, BTreeMap<u8, usize>>;

/// The whole relation for one base slot: the colours a base entry takes to,
/// keyed by the base colour, and the three per-channel relations.
#[derive(Default)]
struct Relation {
    pairs: usize,
    by_colour: BTreeMap<[u8; 3], BTreeMap<[u8; 3], usize>>,
    by_channel: [ChannelRelation; 3],
}

impl Relation {
    fn add(&mut self, base: [u8; 3], nuke: [u8; 3]) {
        self.pairs += 1;
        *self
            .by_colour
            .entry(base)
            .or_default()
            .entry(nuke)
            .or_default() += 1;
        for c in 0..3 {
            *self.by_channel[c]
                .entry(base[c])
                .or_default()
                .entry(nuke[c])
                .or_default() += 1;
        }
    }

    /// Base colours that meet more than one nuke colour, and the widest
    /// spread of any of them in six-bit levels, largest channel.
    fn colour_conflicts(&self) -> (usize, u8) {
        let mut conflicts = 0;
        let mut spread = 0u8;
        for targets in self.by_colour.values() {
            if targets.len() > 1 {
                conflicts += 1;
                for c in 0..3 {
                    let lo = targets.keys().map(|t| t[c]).min().unwrap_or(0);
                    let hi = targets.keys().map(|t| t[c]).max().unwrap_or(0);
                    spread = spread.max(hi - lo);
                }
            }
        }
        (conflicts, spread)
    }

    /// Per channel: base values that meet more than one nuke value, and the
    /// widest spread.
    fn channel_conflicts(&self, channel: usize) -> (usize, u8) {
        let mut conflicts = 0;
        let mut spread = 0u8;
        for targets in self.by_channel[channel].values() {
            if targets.len() > 1 {
                conflicts += 1;
                let lo = *targets.keys().min().unwrap_or(&0);
                let hi = *targets.keys().max().unwrap_or(&0);
                spread = spread.max(hi - lo);
            }
        }
        (conflicts, spread)
    }

    /// The least-squares line `nuke = a × base + b` for one channel over
    /// every pair, and the largest residual in levels.
    fn channel_fit(&self, channel: usize) -> (f64, f64, f64) {
        let mut n = 0.0;
        let (mut sx, mut sy, mut sxx, mut sxy) = (0.0, 0.0, 0.0, 0.0);
        for (base, targets) in &self.by_channel[channel] {
            for (nuke, count) in targets {
                let (x, y, w) = (f64::from(*base), f64::from(*nuke), *count as f64);
                n += w;
                sx += w * x;
                sy += w * y;
                sxx += w * x * x;
                sxy += w * x * y;
            }
        }
        let denominator = n * sxx - sx * sx;
        let a = if denominator.abs() < 1e-9 {
            0.0
        } else {
            (n * sxy - sx * sy) / denominator
        };
        let b = (sy - a * sx) / n;
        let mut worst: f64 = 0.0;
        for (base, targets) in &self.by_channel[channel] {
            for nuke in targets.keys() {
                let predicted = a * f64::from(*base) + b;
                worst = worst.max((f64::from(*nuke) - predicted).abs());
            }
        }
        (a, b, worst)
    }
}

#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn the_nuke_slot_against_every_base_over_the_corpus() {
    let bytes = archive();
    let resources = assembly::bwd_resources(&bytes);
    let scenes = assembly::mission_scenes(&resources);
    assert!(scenes.len() > 100, "{} scenes", scenes.len());

    let mut with_palg = 0usize;
    let mut nuke_tables: BTreeSet<[u8; 768]> = BTreeSet::new();
    let mut neutral_tables: BTreeSet<[u8; 768]> = BTreeSet::new();
    let mut base_tables: [BTreeSet<[u8; 768]>; 3] = Default::default();
    let mut relations: [Relation; 3] = Default::default();
    let mut nuke_palette: Option<Vec<[u8; 3]>> = None;
    // Per base slot, per index: the base colours seen there over the scenes.
    let mut at_index: [Vec<BTreeSet<[u8; 3]>>; 3] =
        std::array::from_fn(|_| vec![BTreeSet::new(); 256]);
    for scene in &scenes {
        let closure = assembly::closure_of(&resources, scene);
        let Some(slots) = palette_flash::slots_for(&bytes, &closure) else {
            continue;
        };
        with_palg += 1;
        let nuke = slots.palette(NUKE_SLOT).expect("the nuke slot resolves");
        nuke_tables.insert(nuke.bytes_6bit());
        neutral_tables.insert(
            slots
                .palette(NEUTRAL_SLOT)
                .expect("the neutral slot resolves")
                .bytes_6bit(),
        );
        let nuke_entries: Vec<[u8; 3]> = nuke.entries().iter().map(|e| e.channels_6bit()).collect();
        nuke_palette.get_or_insert_with(|| nuke_entries.clone());
        for (which, base_slot) in BASES.into_iter().enumerate() {
            let base = slots.palette(base_slot).expect("a base slot resolves");
            base_tables[which].insert(base.bytes_6bit());
            for (index, (entry, nuke_entry)) in base.entries().iter().zip(&nuke_entries).enumerate()
            {
                relations[which].add(entry.channels_6bit(), *nuke_entry);
                at_index[which][index].insert(entry.channels_6bit());
            }
        }
    }
    println!(
        "{with_palg} of {} mission scenes author a PALG",
        scenes.len()
    );
    assert_eq!(with_palg, 68, "the palette document's count");
    assert_eq!(
        nuke_tables.len(),
        1,
        "slot 18 is identifier 101 in every chunk, so one table"
    );
    // The neutral slot a mission opens from is the nuke's table with black
    // for white: one table, identifier 99, black at 241 entries and the
    // same grey ramp at 240 through 254. So the opening fade is a fade from
    // black, and `MERCS_FADES=analytic` shows it as one.
    assert_eq!(
        neutral_tables.len(),
        1,
        "slot 16 is identifier 99 everywhere"
    );
    let neutral = neutral_tables.iter().next().expect("one");
    let black = neutral
        .chunks_exact(3)
        .filter(|entry| *entry == [0, 0, 0])
        .count();
    assert_eq!(black, 241, "the neutral table is black but the ramp");
    for index in 240..=254 {
        assert_eq!(
            &neutral[index * 3..index * 3 + 3],
            &nuke_palette.as_ref().expect("seen")[index],
            "the ramp is the nuke table's at {index}"
        );
    }

    // What the nuke's palette is, on its own terms: how many of its entries
    // are white, how many distinct colours it holds, its range per channel.
    let nuke = nuke_palette.expect("at least one scene");
    let distinct: BTreeSet<[u8; 3]> = nuke.iter().copied().collect();
    let white = nuke.iter().filter(|e| **e == [63, 63, 63]).count();
    let range = |c: usize| {
        let lo = nuke.iter().map(|e| e[c]).min().unwrap_or(0);
        let hi = nuke.iter().map(|e| e[c]).max().unwrap_or(0);
        (lo, hi)
    };
    println!(
        "the nuke palette: {} distinct colours of 256, {white} pure white, six-bit ranges r {:?} g {:?} b {:?}",
        distinct.len(),
        range(0),
        range(1),
        range(2)
    );
    let first: Vec<[u8; 3]> = nuke.iter().take(8).copied().collect();
    println!("its first eight entries: {first:?}");

    // The entries the white-out exempts: which indices, what colour the nuke
    // gives them, and what the bases hold there — one colour in every
    // scene, or many.
    let exempt: Vec<usize> = (0..256).filter(|i| nuke[*i] != [63, 63, 63]).collect();
    println!(
        "the {} entries that are not white: {exempt:?}",
        exempt.len()
    );
    for index in &exempt {
        let held: Vec<String> = BASES
            .iter()
            .enumerate()
            .map(|(which, slot)| {
                let colours = &at_index[which][*index];
                if colours.len() == 1 {
                    format!("slot {slot} always {:?}", colours.iter().next().unwrap())
                } else {
                    format!("slot {slot} {} colours", colours.len())
                }
            })
            .collect();
        println!(
            "  index {index}: nuke {:?}; base {}",
            nuke[*index],
            held.join(", ")
        );
    }
    // And the conflicts themselves, for base slot 0: the base colours that
    // meet more than one nuke colour, with what they meet.
    for (base, targets) in &relations[0].by_colour {
        if targets.len() > 1 {
            println!("  base {base:?} meets {targets:?}");
        }
    }

    // The relation, per base slot.
    for (which, base_slot) in BASES.into_iter().enumerate() {
        let relation = &relations[which];
        let (conflicts, spread) = relation.colour_conflicts();
        println!(
            "base slot {base_slot}: {} distinct base tables, {} pairs, {} distinct base colours, {conflicts} base colours meeting more than one nuke colour, widest spread {spread} levels",
            base_tables[which].len(),
            relation.pairs,
            relation.by_colour.len()
        );
        for (c, name) in ["red", "green", "blue"].into_iter().enumerate() {
            let (channel_conflicts, channel_spread) = relation.channel_conflicts(c);
            let (a, b, worst) = relation.channel_fit(c);
            println!(
                "  {name}: {} base values, {channel_conflicts} meeting more than one nuke value (spread {channel_spread}); best line nuke = {a:.3} x base + {b:.2}, worst residual {worst:.1} levels",
                relation.by_channel[c].len()
            );
        }
    }

    // The verdict the plan's section 4.11 asked for. **Uniform** would be
    // every base colour meeting one nuke colour, or every channel value
    // meeting one, over every base slot; the numbers above say which, and
    // the assertions hold the measurement so a change in the archive
    // handling shows.
    let uniform_by_colour = relations.iter().all(|r| r.colour_conflicts().0 == 0);
    let uniform_by_channel = relations
        .iter()
        .all(|r| (0..3).all(|c| r.channel_conflicts(c).0 == 0));
    println!(
        "verdict: uniform by colour {uniform_by_colour}, uniform per channel {uniform_by_channel}"
    );
    assert!(
        !uniform_by_colour && !uniform_by_channel,
        "the lookup pass stays"
    );

    // What it is instead: a white-out of every index but the reserved grey
    // ramp at 240 through 254, which every base holds identically and the
    // flash leaves alone — and whose greys also occur below 240, where they
    // white out. The exception is on the index, not the colour.
    assert_eq!(white, 241);
    assert_eq!(exempt, (240..=254).collect::<Vec<usize>>());
    for index in &exempt {
        let grey = nuke[*index];
        assert_eq!(grey[0], grey[1]);
        assert_eq!(grey[1], grey[2]);
        for held in &at_index {
            assert_eq!(
                held[*index],
                BTreeSet::from([grey]),
                "index {index} holds the ramp's grey in every base"
            );
        }
    }
    for relation in &relations {
        let (conflicts, _) = relation.colour_conflicts();
        assert_eq!(
            conflicts, 15,
            "the fifteen greys, and only they, go both ways"
        );
        for (base, targets) in &relation.by_colour {
            let is_ramp = base[0] == base[1]
                && base[1] == base[2]
                && exempt.iter().any(|i| nuke[*i] == *base);
            if is_ramp {
                assert_eq!(
                    targets.len(),
                    2,
                    "{base:?}: kept at its index, white elsewhere"
                );
                assert!(targets.contains_key(base) && targets.contains_key(&[63, 63, 63]));
            } else {
                assert_eq!(
                    targets.keys().collect::<Vec<_>>(),
                    vec![&[63u8, 63, 63]],
                    "{base:?} whites out"
                );
            }
        }
    }
}
