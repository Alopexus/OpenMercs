//! What the shell's one-shots must keep doing.
//!
//! The pure half runs everywhere. The archive-backed half needs `MERCS_PRJ`
//! pointed at an original install, because `DATABASE.MW2` is its sibling.

use super::*;

/// Every screen this client can show, so the gate below cannot go stale when
/// a screen is added. See the note on [`every_arrival_names_a_wave_item`].
const EVERY_SCREEN: [Screen; 20] = [
    Screen::Cinematic,
    Screen::Title,
    Screen::NewCareer,
    Screen::Bridge,
    Screen::MercNet,
    Screen::Contracts,
    Screen::Briefing,
    Screen::Departure,
    Screen::Takeoff,
    Screen::Personnel,
    Screen::Hangar,
    Screen::MechLab,
    Screen::Store,
    Screen::Repair,
    Screen::Debrief,
    Screen::Salvage,
    Screen::Ending,
    Screen::Options,
    Screen::SaveLoad,
    Screen::Mission,
];

/// Audit step: 5 tests folded into one; each block is one of them, named in its
/// assertion messages.
#[test]
fn the_announcements_are_bound_as_recovered() {
    // the_callsign_line_belongs_to_the_new_career_screen
    // **Item 80 is the registration screen's line, not a chime.** It was bound
    // to MercNet until the owner flew it on 2026-09-20 and reported hearing
    // "Enter Callsign" where he expected a ComStar chime. The original starts it
    // as the screen where a company is named comes up, which is this client's
    // new-career screen.
    {
        let arrival = arrival(Screen::NewCareer, false).expect("the new-career screen announces");
        assert_eq!(
            arrival.item, 80,
            "the_callsign_line_belongs_to_the_new_career_screen: the registration screen's own line"
        );
        assert_eq!(
            arrival.level, 50,
            "the_callsign_line_belongs_to_the_new_career_screen: the original's level for it"
        );
        assert!(
            !arrival.stand_in,
            "the_callsign_line_belongs_to_the_new_career_screen: this binding is recovered, not invented"
        );
    }
    // the_mercnet_panel_plays_the_comstar_terminal_chime
    // **The ComStar terminal's chime**, which the owner identified from the
    // archive on 2026-09-20 after two guesses from the binary missed. The
    // original holds item 84 in the Starport at level 20 and plays it on the
    // route to the terminal; this client's MercNet panel *is* that terminal —
    // its focus is named `ComStarTerminal`. The item and the level are the
    // original's; the event is this client's, because the original opens no
    // panel for it, it launches a separate program.
    {
        let arrival = arrival(Screen::MercNet, false).expect("MercNet chimes");
        assert_eq!(
            arrival.item, 84,
            "the_mercnet_panel_plays_the_comstar_terminal_chime: the Starport's ComStar terminal chime"
        );
        assert_eq!(
            arrival.level, 20,
            "the_mercnet_panel_plays_the_comstar_terminal_chime: the original's level for it"
        );
        assert!(
            !arrival.stand_in,
            "the_mercnet_panel_plays_the_comstar_terminal_chime: the item and the level are the original's"
        );
    }
    // the_recovered_office_announcements_are_bound
    {
        for (screen, item) in [(Screen::Contracts, 73), (Screen::Personnel, 75)] {
            let arrival = arrival(screen, false).unwrap_or_else(|| panic!("{screen:?} announces"));
            assert_eq!(
                arrival.item, item,
                "the_recovered_office_announcements_are_bound"
            );
            assert_eq!(
                arrival.level, 50,
                "the_recovered_office_announcements_are_bound"
            );
            assert!(
                !arrival.stand_in,
                "the_recovered_office_announcements_are_bound"
            );
        }
    }
    // the_briefing_row_is_still_a_labelled_stand_in
    // **The Briefing row is the one that is not recovered**, and it says so at
    // its site. If this ever stops being a stand-in, the note in
    // `shell_sound.rs` and the row in the divergence register have to move
    // together, and this test is what makes that impossible to forget.
    {
        let arrival = arrival(Screen::Briefing, false).expect("the Briefing stand-in");
        assert_eq!(
            arrival.item, 121,
            "the_briefing_row_is_still_a_labelled_stand_in"
        );
        assert!(
            arrival.stand_in,
            "the_briefing_row_is_still_a_labelled_stand_in: the Dropship's own arrival sound is not recovered; if it has been, \
         retire the stand-in rather than clearing the flag"
        );
    }
    // the_office_announcements_do_not_follow_the_player_aboard
    // Aboard the Dropship the office menus are not the office, so the office's
    // announcements do not follow the player onto the ship.
    {
        for screen in [Screen::Contracts, Screen::Personnel] {
            assert!(
                arrival(screen, true).is_none(),
                "the_office_announcements_do_not_follow_the_player_aboard: {screen:?} deployed"
            );
        }
        assert!(
            arrival(Screen::MercNet, true).is_some(),
            "the_office_announcements_do_not_follow_the_player_aboard: the MercNet panel is aboard too, and still chimes"
        );
    }
}

/// The curtain scales the level rather than muting: half drawn is half level.
#[test]
fn the_curtain_scales_the_level() {
    let mut sound = silent_player();
    sound.volume = 1.0;
    let full = sound.gain_for(60);
    sound.curtain = 0.5;
    let half = sound.gain_for(60);
    assert!((full - 60.0 / FULL_LEVEL).abs() < 1e-6, "{full}");
    assert!(
        (half - full * 0.5).abs() < 1e-6,
        "{half} should halve {full}"
    );
    sound.curtain = 1.0;
    assert_eq!(sound.gain_for(60), 0.0, "black is silent");
}

/// **The bed waits for its room to arrive, not for the curtain.**
///
/// The first attempt keyed on the curtain and shipped the bug the owner
/// reported twice: the curtain reads `0.0` both in a settled room *and* in the
/// stretch between a screen change and the picture beginning to fade, so the
/// bed swapped during that stretch, ahead of the scene. This walks that exact
/// stretch — the curtain still at zero, the room not yet arrived.
#[test]
fn a_bed_does_not_swap_before_the_room_has_arrived() {
    let mut sound = silent_player();
    sound.showing = Some((Screen::Hangar, false));
    sound.bed = bed(Screen::Hangar, false);
    sound.wanted_bed = sound.bed;

    // The screen has changed; the picture has not begun to move. This is the
    // frame the bug fired on.
    sound.update(Screen::Contracts, false, 0.0, false);
    assert_eq!(
        sound.wanted_bed,
        bed(Screen::Contracts, false),
        "the new room is wanted at once"
    );
    assert_eq!(
        sound.bed,
        bed(Screen::Hangar, false),
        "but the bed is still the room being left"
    );

    // Part-way through the fade, still not arrived.
    sound.update(Screen::Contracts, false, 0.6, false);
    assert_eq!(sound.bed, bed(Screen::Hangar, false), "still the old room");
    assert!(sound.pending_arrival.is_some(), "the announcement is owed");

    // The scene switches at black: the room has arrived.
    sound.update(Screen::Contracts, false, 1.0, true);
    assert_eq!(
        sound.bed,
        bed(Screen::Contracts, false),
        "swapped on arrival"
    );
    assert!(
        sound.pending_arrival.is_some(),
        "the announcement still waits: the picture is black"
    );

    // And the announcement once the picture is back.
    sound.update(Screen::Contracts, false, 0.0, true);
    assert!(
        sound.pending_arrival.is_none(),
        "released when the room is on screen"
    );
}

/// A screen change within one room is settled throughout, so it takes at once
/// — moving between two panels of the same room must not stall.
#[test]
fn a_change_within_one_room_takes_at_once() {
    let mut sound = silent_player();
    sound.showing = Some((Screen::Contracts, false));
    sound.bed = bed(Screen::Contracts, false);
    sound.wanted_bed = sound.bed;
    sound.update(Screen::Store, false, 0.0, true);
    assert_eq!(sound.bed, bed(Screen::Store, false), "settled, so no wait");
}

fn silent_player() -> ShellSound {
    ShellSound {
        takeoff: Arc::new(Mutex::new(None)),
        bank: None,
        voices: Arc::new(Mutex::new(Voices::default())),
        _stream: None,
        failed: Arc::new(AtomicBool::new(false)),
        enabled: true,
        volume: 1.0,
        showing: None,
        letter: false,
        waiting: false,
        bed: None,
        wanted_bed: None,
        pending_arrival: None,
        curtain: 0.0,
        chatter_free_at: None,
        chatter: None,
        seed: 0x9E37_79B9,
        history: Vec::new(),
    }
}

/// Nothing may name an item outside the archive's block of sounds, and every
/// level must be one the original's setter would accept.
///
/// This walks **every** screen rather than the bound ones, so a new screen
/// with a bad binding fails here instead of at runtime.
#[test]
fn every_arrival_names_a_wave_item() {
    let mut bound = 0;
    for screen in EVERY_SCREEN {
        for deployed in [false, true] {
            let Some(arrival) = arrival(screen, deployed) else {
                continue;
            };
            bound += 1;
            assert!(
                (49..=121).contains(&arrival.item),
                "{screen:?}: item {} is outside DATABASE.MW2's sounds",
                arrival.item
            );
            assert!(
                arrival.level <= FULL_LEVEL as u32,
                "{screen:?}: level {} is past the top of the scale",
                arrival.level
            );
        }
    }
    assert!(bound >= 4, "the bindings vanished: {bound}");
}

/// The mixer: a voice plays once, at its gain, and then retires itself.
#[test]
fn a_voice_plays_once_and_retires() {
    let clip = Clip {
        samples: Arc::new(vec![1.0; 100]),
        rate: 100,
        channels: 1,
    };
    let mut voices = Voices::default();
    voices.playing.push(Voice {
        clip,
        position: 0.0,
        gain: 0.5,
    });
    // At the same rate, one output frame consumes one source sample.
    let mut out = [0.0f32; 50];
    voices.render(&mut out, 1, 100);
    assert!(
        out.iter().all(|s| (*s - 0.5).abs() < 1e-6),
        "the gain should be applied: {:?}",
        &out[..4]
    );
    assert_eq!(voices.playing.len(), 1, "still half to go");
    voices.render(&mut out, 1, 100);
    assert!(voices.playing.is_empty(), "the voice should have retired");
    let mut out = [1.0f32; 8];
    voices.render(&mut out, 1, 100);
    assert!(out.iter().all(|s| *s == 0.0), "silence once nothing plays");
}

/// Two sounds at once sum, and the sum is held inside full scale.
#[test]
fn overlapping_voices_sum_without_clipping() {
    let clip = Clip {
        samples: Arc::new(vec![1.0; 64]),
        rate: 100,
        channels: 1,
    };
    let mut voices = Voices::default();
    for _ in 0..4 {
        voices.playing.push(Voice {
            clip: clip.clone(),
            position: 0.0,
            gain: 0.5,
        });
    }
    let mut out = [0.0f32; 16];
    voices.render(&mut out, 2, 100);
    assert!(
        out.iter().all(|s| *s <= 1.0 && *s >= -1.0),
        "four half-gain voices must not leave full scale: {:?}",
        &out[..4]
    );
    assert!(out[0] > 0.9, "and they should actually sum: {}", out[0]);
}

/// A player with no archive and no device must be inert rather than a panic,
/// because that is how a contributor without the original runs the client.
#[test]
fn a_player_without_an_archive_is_silent_but_alive() {
    let mut sound = silent_player();
    assert!(!sound.available());
    sound.update(Screen::Bridge, false, 0.0, true);
    sound.update(Screen::MercNet, false, 0.0, true);
    sound.play(Arrival {
        item: 80,
        level: 50,
        stand_in: false,
    });
    assert!(sound.history().is_empty(), "nothing can have been played");
    assert!(!sound.describe().is_empty());
}

/// Audit step: 4 tests folded into one; each block is one of them, named in its
/// assertion messages.
#[test]
fn the_rooms_hold_the_beds_the_original_gave_them() {
    // the_four_rooms_hold_the_beds_the_original_gave_them
    // The rooms the owner named, with the items and levels the recovery read.
    {
        for (screen, item, level) in [
            (Screen::Bridge, 63, UNSET_BED_LEVEL),
            (Screen::Contracts, 61, 30),
            (Screen::Hangar, 58, 10),
            (Screen::MechLab, 102, 10),
            (Screen::Briefing, 55, 30),
        ] {
            let bed = bed(screen, false).unwrap_or_else(|| panic!("{screen:?} holds a bed"));
            assert_eq!(
                bed.item, item,
                "the_four_rooms_hold_the_beds_the_original_gave_them: {screen:?}"
            );
            assert_eq!(
                bed.level, level,
                "the_four_rooms_hold_the_beds_the_original_gave_them: {screen:?}"
            );
        }
    }
    // the_dropship_carries_its_own_bed_over_the_office
    // Deployed, every office menu is aboard the ship and takes the Dropship's
    // own bed, which its four screens share.
    {
        for screen in [
            Screen::Bridge,
            Screen::MercNet,
            Screen::Contracts,
            Screen::Personnel,
            Screen::Store,
            Screen::Debrief,
        ] {
            let bed = bed(screen, true).unwrap_or_else(|| panic!("{screen:?} deployed"));
            assert_eq!(
                bed.item, 64,
                "the_dropship_carries_its_own_bed_over_the_office: {screen:?} deployed"
            );
            assert_eq!(
                bed.level, 30,
                "the_dropship_carries_its_own_bed_over_the_office"
            );
            assert!(
                !bed.level_supplied,
                "the_dropship_carries_its_own_bed_over_the_office"
            );
        }
        assert_ne!(
            bed(Screen::Contracts, false).unwrap().item,
            bed(Screen::Contracts, true).unwrap().item,
            "the_dropship_carries_its_own_bed_over_the_office: the office and the ship are different rooms"
        );
    }
    // the_titles_options_keep_the_main_menus_loop
    // **Silence is an answer.** The original's salvage screen builds four
    // one-shots and no looping sound, so this client's is silent too. A future
    // reader who "fixes" this by giving it a bed is inventing one.
    // **The title's options keep the main menu's loop**, the owner's request
    // of 2026-09-24. The same options opened from the Bridge are the career's
    // and keep their silence, and the title's other pages keep their own beds.
    {
        let title = bed(Screen::Title, false);
        assert!(
            title.is_some(),
            "the_titles_options_keep_the_main_menus_loop"
        );
        assert_eq!(
            bed(heard_as(Screen::Options, true), false),
            title,
            "the_titles_options_keep_the_main_menus_loop"
        );
        assert_eq!(
            heard_as(Screen::Options, false),
            Screen::Options,
            "the_titles_options_keep_the_main_menus_loop"
        );
        assert_eq!(
            bed(heard_as(Screen::Options, false), false),
            None,
            "the_titles_options_keep_the_main_menus_loop"
        );
        for page in [Screen::NewCareer, Screen::SaveLoad] {
            assert_eq!(
                heard_as(page, true),
                page,
                "the_titles_options_keep_the_main_menus_loop: {page:?} has a bed of its own"
            );
        }
    }
    // salvage_has_no_bed_because_the_original_has_none
    {
        assert!(
            bed(Screen::Salvage, false).is_none(),
            "salvage_has_no_bed_because_the_original_has_none"
        );
        assert!(
            bed(Screen::Salvage, true).is_none(),
            "salvage_has_no_bed_because_the_original_has_none"
        );
        assert!(
            bed(Screen::Mission, false).is_none(),
            "salvage_has_no_bed_because_the_original_has_none: a flight is not the shell"
        );
    }
}

/// Every bed must name an item the recovery lists as a looping one. A level
/// must be on the scale, and the supplied-level flag must agree with the
/// lever.
#[test]
fn every_bed_names_a_recovered_looping_item() {
    // The ten items the original ever loops. See shell-audio.md.
    const LOOPING: [u32; 10] = [49, 55, 58, 59, 61, 63, 64, 96, 102, 105];
    let mut bound = 0;
    for screen in EVERY_SCREEN {
        for deployed in [false, true] {
            let Some(bed) = bed(screen, deployed) else {
                continue;
            };
            bound += 1;
            assert!(
                LOOPING.contains(&bed.item),
                "{screen:?}: item {} is not one the original loops",
                bed.item
            );
            assert!(
                bed.level >= 1 && bed.level <= FULL_LEVEL as u32,
                "{screen:?}: level {}",
                bed.level
            );
        }
    }
    assert!(bound >= 10, "the beds vanished: {bound}");
}

/// **No bed may also be a one-shot.** The original draws them from disjoint
/// sets, and a screen that announced itself with its own room tone would be
/// this project's invention.
#[test]
fn a_bed_is_never_also_an_arrival() {
    for screen in EVERY_SCREEN {
        for deployed in [false, true] {
            if let (Some(bed), Some(arrival)) = (bed(screen, deployed), arrival(screen, deployed)) {
                assert_ne!(
                    bed.item, arrival.item,
                    "{screen:?}: item {} is both the room and the announcement",
                    bed.item
                );
            }
        }
    }
}

/// The bed loops rather than ending, and reaches its level through a ramp
/// rather than a cut.
#[test]
fn a_bed_loops_and_ramps_to_its_level() {
    let mut voices = Voices {
        opening: None,
        playing: Vec::new(),
        bed: Some(Bed {
            clip: Clip {
                samples: Arc::new(vec![1.0; 16]),
                rate: 1000,
                channels: 1,
            },
            position: 0.0,
            gain: 0.0,
            target: 1.0,
            leaving: false,
        }),
    };
    // One second of output at 1 kHz: sixty-two times round a 16-sample loop.
    let mut out = [0.0f32; 1000];
    voices.render(&mut out, 1, 1000);
    assert!(voices.bed.is_some(), "a bed does not end");
    assert!(out[0] < 0.05, "it starts from silence: {}", out[0]);
    assert!(
        out[999] > 0.95,
        "and reaches its level within a second: {}",
        out[999]
    );
    // Asked to leave, it fades and then goes.
    if let Some(bed) = &mut voices.bed {
        bed.target = 0.0;
        bed.leaving = true;
    }
    voices.render(&mut out, 1, 1000);
    assert!(voices.bed.is_none(), "a leaving bed is dropped once silent");
}

thread_local! {
    /// **The unset level's lever, as a test sets it**: on this thread only,
    /// so no other test's beds read it (H2). `None` reads the environment.
    pub(super) static UNSET_LEVER: std::cell::Cell<Option<bool>> =
        const { std::cell::Cell::new(None) };
}

/// The lever puts the three unset levels back to the original's default.
#[test]
fn the_lever_restores_the_original_unset_level() {
    assert!(classic_unset_lever(Some("classic")));
    assert!(classic_unset_lever(Some("original")));
    assert!(classic_unset_lever(Some("1")));
    assert!(!classic_unset_lever(Some("0")));
    assert!(!classic_unset_lever(None));
    UNSET_LEVER.with(|lever| lever.set(Some(true)));
    let bridge = bed(Screen::Bridge, false).expect("the Starport");
    assert_eq!(bridge.level, ORIGINAL_UNSET_LEVEL, "the original's default");
    assert!(
        !bridge.level_supplied,
        "nothing is supplied under the lever"
    );
    // A room the original does set a level on is untouched by the lever.
    assert_eq!(bed(Screen::Hangar, false).unwrap().level, 10);
    UNSET_LEVER.with(|lever| lever.set(None));
}

/// Audit step: 3 tests folded into one; each block is one of them, named in its
/// assertion messages.
#[test]
fn the_chatter_tables_are_the_originals() {
    // the_bay_and_the_starport_both_have_chatter
    // The rooms the owner asked about: the bay and the Starport both chatter.
    {
        let bay = chatter(Screen::Hangar, false).expect("the bay chatters");
        assert_eq!(
            bay.len(),
            29,
            "the_bay_and_the_starport_both_have_chatter: the bay hub's table"
        );
        for screen in [Screen::MechLab, Screen::Repair] {
            assert_eq!(
                chatter(screen, false),
                Some(bay),
                "the_bay_and_the_starport_both_have_chatter: {screen:?} is the same room"
            );
        }
        let port = chatter(Screen::Bridge, false).expect("the Starport chatters");
        // Twenty-five in the original, one of them withheld: see
        // `the_starport_does_not_draw_the_glitched_clip`.
        assert_eq!(port.len(), 24, "the_bay_and_the_starport_both_have_chatter");
        assert_ne!(
            port, bay,
            "the_bay_and_the_starport_both_have_chatter: the two rooms draw from different tables"
        );
    }
    // the_rooms_without_a_picker_stay_quiet
    // **Silence is an answer here too.** The office, the arms dealer, the lab
    // panel and the Dropship run no picker in the original.
    {
        for screen in [
            Screen::Contracts,
            Screen::Personnel,
            Screen::Store,
            Screen::Briefing,
        ] {
            assert!(
                chatter(screen, false).is_none(),
                "the_rooms_without_a_picker_stay_quiet: {screen:?}"
            );
        }
        for screen in EVERY_SCREEN {
            assert!(
                chatter(screen, true).is_none(),
                "the_rooms_without_a_picker_stay_quiet: {screen:?} deployed"
            );
        }
    }
    // every_chatter_entry_is_a_real_item
    // Every entry of every table must be an item the archive holds, and every
    // table must carry some silence — the pauses are what makes it chatter
    // rather than a stream.
    {
        let mut tables = 0;
        for screen in EVERY_SCREEN {
            let Some(table) = chatter(screen, false) else {
                continue;
            };
            tables += 1;
            for &item in table {
                assert!(
                    (49..=121).contains(&item),
                    "every_chatter_entry_is_a_real_item: {screen:?}: item {item}"
                );
            }
            let silences = table.iter().filter(|i| **i == SILENCE_ITEM).count();
            assert!(
                silences > 0,
                "every_chatter_entry_is_a_real_item: {screen:?}: no pauses at all"
            );
            assert!(
                silences < table.len(),
                "every_chatter_entry_is_a_real_item: {screen:?}: nothing but pauses"
            );
        }
        assert!(
            tables >= 2,
            "every_chatter_entry_is_a_real_item: the chatter vanished"
        );
    }
}

/// **Item 88 is never drawn, and nothing puts it back.**
///
/// It carries a 95 ms burst of full-scale noise — 0.886 RMS against 0.036 for
/// the rest of its own clip — which the owner reported on 2026-09-20. Every
/// other entry of the original's table survives, in its original order and
/// with silence's weighting untouched.
#[test]
fn the_starport_withholds_the_glitched_clip() {
    let port = chatter(Screen::Bridge, false).expect("the Starport chatters");
    assert!(
        !port.contains(&GLITCHED_CHATTER_ITEM),
        "the glitched clip is still drawn"
    );
    assert_eq!(port.len(), 24, "the original's 25 less the one");
    assert_eq!(
        port.iter().filter(|i| **i == SILENCE_ITEM).count(),
        6,
        "silence keeps the six draws the original gives it"
    );
    // Every screen that shares the Starport's table gets the same treatment.
    for screen in [Screen::Departure, Screen::MercNet, Screen::NewCareer] {
        assert_eq!(chatter(screen, false), Some(port), "{screen:?}");
    }
    // And the bay's table, which never held it, is untouched.
    assert_eq!(chatter(Screen::Hangar, false).unwrap().len(), 29);
}

/// Audit step: 3 tests folded into one; each block is one of them, named in its
/// assertion messages.
#[test]
fn the_chatter_keeps_its_spacing() {
    // the_chatter_waits_for_the_last_one_to_finish
    // The chatter draws when the last sound has finished and not before, which
    // is the original's own spacing — it has no timer.
    {
        let mut sound = silent_player();
        sound.showing = Some((Screen::Hangar, false));
        // With no bank nothing sounds, but the spacing is still kept, which is
        // what this checks.
        sound.update(Screen::Hangar, false, 0.0, true);
        let first = sound.chatter_free_at.expect("a draw happened");
        sound.update(Screen::Hangar, false, 0.0, true);
        assert_eq!(
            sound.chatter_free_at,
            Some(first),
            "the_chatter_waits_for_the_last_one_to_finish: a second draw must not happen while the first is still running"
        );
    }
    // the_chatter_holds_through_a_transition
    // Nothing is announced over a transition or into a black screen.
    {
        let mut sound = silent_player();
        sound.showing = Some((Screen::Hangar, false));
        sound.update(Screen::Hangar, false, 0.5, false);
        assert!(
            sound.chatter_free_at.is_none(),
            "the_chatter_holds_through_a_transition: not while moving rooms"
        );
        sound.update(Screen::Hangar, false, 1.0, true);
        assert!(
            sound.chatter_free_at.is_none(),
            "the_chatter_holds_through_a_transition: not into a black screen"
        );
        sound.update(Screen::Hangar, false, 0.0, true);
        assert!(
            sound.chatter_free_at.is_some(),
            "the_chatter_holds_through_a_transition: and now it may"
        );
    }
    // the_chatter_does_not_carry_between_rooms
    // Changing room starts the new room's chatter clean rather than carrying a
    // debt from the last one.
    {
        let mut sound = silent_player();
        sound.showing = Some((Screen::Hangar, false));
        sound.update(Screen::Hangar, false, 0.0, true);
        assert!(
            sound.chatter_free_at.is_some(),
            "the_chatter_does_not_carry_between_rooms"
        );
        sound.update(Screen::Contracts, false, 0.0, true);
        assert!(
            sound.chatter_free_at.is_none(),
            "the_chatter_does_not_carry_between_rooms: the office runs no picker, so nothing is owed"
        );
        assert!(
            sound.chatter.is_none(),
            "the_chatter_does_not_carry_between_rooms"
        );
    }
}

/// The doors: the Starport's Dropship door is its own sound, and the rest
/// share one, each at the level the original sets.
#[test]
fn each_door_plays_the_sound_the_original_gives_it() {
    use crate::shell_navigation::Door;
    assert_eq!(door(Door::PortShip).item, 68, "the Dropship's door");
    assert_eq!(door(Door::PortShip).level, 40);
    for which in [Door::PortOffice, Door::OfficePort, Door::OfficeBay] {
        assert_eq!(door(which).item, 67, "{which:?} is the ordinary door");
        assert!(!door(which).stand_in);
    }
    assert_eq!(door(Door::PortOffice).level, 30, "the Starport's own level");
    assert_eq!(door(Door::OfficePort).level, 40, "the office's");
}

// ---------------------------------------------------------------- archive

fn bank() -> Option<Bank> {
    if std::env::var("MERCS_PRJ").is_err() {
        return None;
    }
    Bank::open().ok()
}

/// **The corpus check.** Every item this module names must decode, and must
/// be the shape `docs/behavior/shell-audio.md` records — otherwise a binding
/// is pointing at the wrong archive, which is exactly the mistake the
/// recovery was written to close.
#[test]
#[ignore = "needs an original install; set MERCS_PRJ"]
fn every_bound_item_decodes_from_the_original_archive() {
    let mut bank = bank().expect("DATABASE.MW2 beside MERCS_PRJ");
    let mut checked = 0;
    for screen in EVERY_SCREEN {
        for deployed in [false, true] {
            let Some(arrival) = arrival(screen, deployed) else {
                continue;
            };
            let clip = bank
                .clip(arrival.item)
                .unwrap_or_else(|| panic!("{screen:?}: item {} does not decode", arrival.item));
            let seconds = clip.frames() as f32 / clip.rate as f32;
            println!(
                "  {screen:?}{} item {:>3} level {:>3} {:>5} Hz {:.2}s{}",
                if deployed { " (deployed)" } else { "" },
                arrival.item,
                arrival.level,
                clip.rate,
                seconds,
                if arrival.stand_in { "  [stand-in]" } else { "" },
            );
            assert!(
                matches!(clip.rate, 11025 | 22050),
                "{screen:?}: {} Hz is not a rate this archive uses",
                clip.rate
            );
            assert!(
                (0.2..=10.0).contains(&seconds),
                "{screen:?}: {seconds:.2}s is not a one-shot"
            );
            checked += 1;
        }
    }
    assert!(checked >= 4, "nothing was checked");
}

/// The same for the beds, and the shape that makes one a bed: the original's
/// looping items are seconds long, not fractions, and steady enough to be
/// room tone. A binding that picked up a click by mistake fails here.
#[test]
#[ignore = "needs an original install; set MERCS_PRJ"]
fn every_bound_bed_decodes_and_is_long_enough_to_loop() {
    let mut bank = bank().expect("DATABASE.MW2 beside MERCS_PRJ");
    let mut seen = std::collections::BTreeSet::new();
    for screen in EVERY_SCREEN {
        for deployed in [false, true] {
            let Some(bed) = bed(screen, deployed) else {
                continue;
            };
            let clip = bank
                .clip(bed.item)
                .unwrap_or_else(|| panic!("{screen:?}: item {} does not decode", bed.item));
            let seconds = clip.frames() as f32 / clip.rate as f32;
            if seen.insert(bed.item) {
                println!(
                    "  item {:>3}  {:>5} Hz  {seconds:.2}s  first at {screen:?}{}",
                    bed.item,
                    clip.rate,
                    if deployed { " (deployed)" } else { "" },
                );
            }
            assert!(
                seconds >= 3.0,
                "{screen:?}: item {} is {seconds:.2}s, too short to be a room tone",
                bed.item
            );
            let peak = clip.samples.iter().fold(0.0f32, |acc, s| acc.max(s.abs()));
            assert!(
                peak > 0.01,
                "{screen:?}: item {} is silent, so the room would be too",
                bed.item
            );
        }
    }
    assert!(seen.len() >= 6, "too few distinct beds: {}", seen.len());
}

/// **The three stereo beds must stay stereo.** They are the only two-channel
/// audio in the archive and the most expensively authored thing in it — the
/// Mech bay's, the office's and the arms dealer's. The decoder folded them to
/// mono until 2026-09-20, which threw the image away in exactly the rooms the
/// request is about; this is the guard against that returning.
#[test]
#[ignore = "needs an original install; set MERCS_PRJ"]
fn the_stereo_beds_are_still_stereo() {
    let mut bank = bank().expect("DATABASE.MW2 beside MERCS_PRJ");
    for item in [58, 59, 61] {
        let clip = bank.clip(item).unwrap_or_else(|| panic!("item {item}"));
        assert_eq!(clip.channels, 2, "item {item} is one of the stereo beds");
        // And the two channels must actually differ, or it is a mono
        // recording wearing two channels and the fold was costing nothing.
        let frames = clip.frames();
        let spread: f32 = (0..frames)
            .step_by(97)
            .map(|f| (clip.sample(f, 0) - clip.sample(f, 1)).abs())
            .sum();
        assert!(spread > 0.0, "item {item}'s channels are identical");
    }
    // And a one-shot is mono, so the announcement path is not paying for a
    // channel it does not have.
    assert_eq!(bank.clip(80).expect("item 80").channels, 1);
}

/// The archive is the one the recovery describes: 121 items, of which 49–121
/// are waves. A mismatch means `MERCS_PRJ` points at a different edition, and
/// the item numbers above would then be someone else's.
#[test]
#[ignore = "needs an original install; set MERCS_PRJ"]
fn the_archive_is_the_one_the_recovery_read() {
    let mut bank = bank().expect("DATABASE.MW2 beside MERCS_PRJ");
    assert_eq!(bank.index.items.len(), 121, "item count");
    let mut waves = 0;
    for item in 1..=121u32 {
        if bank.decode(item).is_some() {
            assert!(item >= 49, "item {item} decodes as a wave but is below 49");
            waves += 1;
        }
    }
    assert_eq!(waves, 73, "the block of sounds is items 49..=121");
    // Item 119 is the silence the announcement tables are weighted with, and
    // it must still be silent: the chatter rule is built on it.
    let silence = bank.clip(119).expect("item 119");
    assert!(
        silence.samples.iter().all(|s| *s == 0.0),
        "item 119 is the archive's digital silence"
    );
}

/// **The takeoff is heard through the roof**: the muffle keeps a low rumble
/// and all but removes a high whine.
#[test]
fn the_muffle_keeps_the_rumble_and_takes_the_whine() {
    let rate = 22050;
    let tone = |hz: f32| -> Vec<f32> {
        (0..rate)
            .map(|i| (std::f32::consts::TAU * hz * i as f32 / rate as f32).sin())
            .collect()
    };
    let level = |s: &[f32]| {
        (s[rate as usize / 2..].iter().map(|x| x * x).sum::<f32>() / (rate as f32 / 2.)).sqrt()
    };
    let (mut low, mut high) = (tone(80.), tone(5000.));
    muffle(&mut low, 1, rate, TAKEOFF_MUFFLE_HZ);
    muffle(&mut high, 1, rate, TAKEOFF_MUFFLE_HZ);
    assert!(level(&low) > 0.6, "{}", level(&low));
    assert!(level(&high) < 0.05, "{}", level(&high));
}

/// **The takeoff decodes from the install's own `MTO.SMK`**: stereo 22 kHz,
/// as long as the movie, which is what the ambience's takeoff lasts.
#[test]
#[ignore = "needs the original install's SMK folder"]
fn the_takeoff_decodes_from_the_install() {
    let clip = takeoff_clip().unwrap();
    assert_eq!((clip.rate, clip.channels), (22050, 2));
    let seconds = clip.frames() as f64 / f64::from(clip.rate);
    assert!(
        (seconds - crate::shell_ambience::TAKEOFF_SECONDS).abs() < 0.5,
        "{seconds}"
    );
    assert!(clip.samples.iter().any(|s| s.abs() > 0.05), "audible");
}

/// **The main menu's sound, as the owner asked on 2026-12-09 and 2026-12-10**:
/// the fire loop is Kh0rnz's `fire_large.wav` by default and his
/// `fireloop.WAV` by the lever (the library's mono 44,100 Hz files, lifted by
/// their trims to one level), each join as smooth as the inside of its file,
/// so the bed's wrap makes no click; "Idle Giants" is the track the title asks
/// the shell's music for, its first play from 19 s; and the levers
/// (`MERCS_MENU_FIRE=fireloop` or `original`, `MERCS_MENU_MUSIC=start` or
/// `off`) give the flown builds' back.
#[test]
fn the_main_menu_plays_kh0rnzs_fire_loop_looped_clean_and_idle_giants() {
    use crate::music::beds::{self, Cue, Situation};

    // The fire loops: fire_large (the default since 2026-12-11) and the
    // fireloop flown on checklist 9, each decoded as the shell loads it.
    for (fire, length) in [(MenuFire::Large, 9.78), (MenuFire::Fireloop, 9.88)] {
        let (file, trim_db) = fire.file().expect("one of Kh0rnz's");
        let clip = menu_fire_clip(file, trim_db).expect("the library's loop decodes");
        assert_eq!(
            (clip.rate, clip.channels),
            (44_100, 1),
            "{file}: mono at 44,100 Hz"
        );
        let seconds = clip.frames() as f32 / clip.rate as f32;
        assert!(
            (seconds - length).abs() < 0.05,
            "{file} is {length} s, not the archive's 3.52 s item 49: {seconds}"
        );
        let trim = 10f32.powf(trim_db / 20.0);
        let peak = clip.samples.iter().fold(0f32, |m, s| m.max(s.abs()));
        assert!(
            (0.3..1.0).contains(&(peak / trim)),
            "{file} sits under full scale, with the trim on top: {peak}"
        );
        // The join, last sample to first, against the file's own steps.
        let samples = &clip.samples;
        let mut steps: Vec<f32> = samples.windows(2).map(|w| (w[1] - w[0]).abs()).collect();
        let join = (samples[0] - samples[samples.len() - 1]).abs();
        steps.sort_by(f32::total_cmp);
        let p99 = steps[steps.len() * 99 / 100];
        assert!(
            join < p99,
            "{file}: the join is a step of {join}, the file's own 99th-percentile step is {p99}: a click"
        );
    }
    // The two sit at one level as played: each trim lifts its file to the
    // flown loop's -10.5 LUFS (fire_large's file measures 0.3 LU over the
    // fireloop's, so its trim is 0.3 dB under).
    assert!((MENU_FIRE_TRIM_DB - MENU_FIRE_LARGE_TRIM_DB - 0.3).abs() < 1e-4);
    // Their place: still item 49 at the original's level 30 for the title.
    let bed = bed(Screen::Title, false).expect("the title holds a bed");
    assert_eq!((bed.item, bed.level), (TITLE_BED_ITEM, 30));

    // The lever: unset, fire_large; its words give the flown loop and the
    // archive's.
    assert_eq!(MenuFire::by_lever(None), MenuFire::Large);
    assert_eq!(MenuFire::by_lever(Some("remade")), MenuFire::Large);
    assert_eq!(MenuFire::by_lever(Some("fireloop")), MenuFire::Fireloop);
    assert_eq!(MenuFire::by_lever(Some("flown")), MenuFire::Fireloop);
    for word in ["original", "off", "0", "archive"] {
        assert_eq!(MenuFire::by_lever(Some(word)), MenuFire::Original);
    }
    assert_eq!(MenuFire::Original.file(), None, "item 49 from the archive");

    // The music: the title (and its Options page) asks for 01 Idle Giants,
    // one track looped; a room is as it was; the lever gives silence.
    let title = Situation {
        main_menu: true,
        ..Situation::default()
    };
    assert_eq!(beds::cue(&title), Cue::Single(1));
    assert_eq!(
        beds::cue(&Situation {
            main_menu: false,
            ..Situation::default()
        }),
        Cue::Silence,
        "the title's silence of the flown builds, with the lever off"
    );
    assert_eq!(
        beds::cue(&Situation {
            yielding: true,
            ..title
        }),
        Cue::Silence,
        "narration still outranks it"
    );
    assert!(beds::main_menu_music(None) && !beds::main_menu_music(Some("off")));
    assert_eq!(
        beds::cue(&Situation {
            room: Some("mechbay"),
            ..Situation::default()
        }),
        Cue::Rotation(&[1, 3]),
        "the MechBay's rotation is unchanged"
    );
    let library = crate::music::Library::discover();
    assert!(
        library.is_empty() || library.title(1) == Some("Idle Giants (Götterdämmerung Cover)"),
        "track 1 is Idle Giants where the music is found"
    );

    // Its first play from 19 s (2026-12-11); `start` as flown, a number of
    // seconds another mark.
    assert_eq!(beds::main_menu_from(None, None), 19.0);
    assert_eq!(beds::main_menu_from(Some("start"), Some("245")), 0.0);
    assert_eq!(beds::main_menu_from(None, Some("245")), 245.0);
    assert_eq!(beds::main_menu_from(None, Some("soon")), 19.0);
    // A start at the mark hears what a play from the start hears there.
    if !library.is_empty() {
        let mut whole = library.open(1).expect("Idle Giants opens");
        let mut skipped = library.open(1).expect("Idle Giants opens");
        let mark = (19.0 * 48_000.0) as usize;
        let mut before = Vec::new();
        whole.fill(&mut before, mark + 4_800).expect("decodes");
        skipped.start_at(19.0);
        let mut after = Vec::new();
        skipped.fill(&mut after, 4_800).expect("decodes");
        assert_eq!(
            &before[mark..],
            &after[..],
            "the frames from 19 s, either way"
        );
        // And its loop is from the start.
        skipped.rewind().expect("rewinds");
        let mut again = Vec::new();
        skipped.fill(&mut again, 4_800).expect("decodes");
        assert_eq!(&before[..4_800], &again[..], "a rewind plays from 0 s");
    }

    // The shell's music is fed between frames as well; the lever's `frames`
    // feeds it on drawn frames alone, as flown.
    assert!(crate::music::feeds_between_frames(None));
    assert!(!crate::music::feeds_between_frames(Some("frames")));
}

#[test]
fn letter_defers_until_chime_then_restores_bed_level() {
    let mut sound = silent_player();
    sound.showing = Some((Screen::MercNet, false));
    sound.pending_arrival = arrival(Screen::MercNet, false);
    assert!(!sound.quiet());
    sound.pending_arrival = None;
    sound.curtain = 0.25;
    assert!(!sound.quiet());
    sound.curtain = 0.;
    assert!(sound.quiet());
    sound.bed = Some(recovered(49, 20));
    let clip = Clip {
        samples: Arc::new(vec![0.1; 512]),
        rate: 8000,
        channels: 1,
    };
    sound.voices.lock().unwrap().bed = Some(Bed {
        clip,
        position: 0.,
        gain: 0.,
        target: 0.,
        leaving: false,
    });
    sound.letter_mix(true, false);
    let level = || sound.voices.lock().unwrap().bed.as_ref().unwrap().target;
    assert!((level() - 0.32 * 20. / FULL_LEVEL).abs() < 1e-6);
    sound.letter_mix(false, false);
    assert!(
        (sound.voices.lock().unwrap().bed.as_ref().unwrap().target - 20. / FULL_LEVEL).abs() < 1e-6
    );
}
