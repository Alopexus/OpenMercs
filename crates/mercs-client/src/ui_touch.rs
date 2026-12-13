//! **The touch shell's plumbing** (lane touch-0, the touch mechanics
//! check's item 0; the owner, 2026-12-05: "1-3 all as recommended").
//!
//! Three things the later touch lanes (the kit, the boards) build on, and
//! nothing they draw:
//!
//! - **The switch**, [`touch_shell`]: on under the touch host (Android), or
//!   on the desktop with [`TOUCH_SHELL_LEVER`]`=on`. Not the Enhanced
//!   preset: the shell's pages are chosen before a preset is.
//! - **A finger reaches the toolkit** in every [`super::UiHost`]: a
//!   `WindowEvent::Touch` becomes the pointer events egui asks a touch
//!   screen for (`egui::Event::PointerButton`'s own contract: on touch-down
//!   `PointerMoved` then the press; on touch-up the release then
//!   `PointerGone`). **One finger is the pointer**; a second finger down
//!   at the same time is ignored until the first lifts. The click slop is
//!   the touch scale's ([`CLICK_SLOP`], [`CLICK_SECONDS`]). A tap whose
//!   press and release arrive between two runs is cut at the release and
//!   the rest held back one run ([`held_from`]): egui 0.32 clicks such a
//!   tap anyway (the tests pin it), but no pass would see the press, so a
//!   fast tap would never show the kit's pressed look ("pressed on
//!   touch-down"). **A finger that scrolls drops the press**: egui clears
//!   the pressed widget as soon as the press can no longer be a click
//!   (`interaction.rs`, `could_any_button_be_click`), so a row's
//!   `is_pointer_button_down_on` tint does not stay lit through a scroll
//!   (the touch mechanics check's section 0, point 3, does not hold).
//! - **The fit frame**, [`fit_scale`]: the kit's 960 x 440 frame fitted to
//!   the display, a 48-unit target never under 44 dp.
//!
//! The desktop's default is untouched: with the switch off a touch is
//! ignored, as before (Windows also hands a touch screen's finger over as
//! the mouse), the scale is the reference height's and the slop egui's.

use std::sync::OnceLock;

use winit::event::{Touch, TouchPhase};

/// The kit's first shared pieces: the column, the buttons, the bottom bar,
/// the type sizes and the focus ring (touch-1).
#[path = "ui_touch_kit.rs"]
pub mod kit;

/// **`MERCS_TOUCH_SHELL`**: `on` (or `1`) turns the touch shell on on the
/// desktop, to try it with the mouse or a touch screen; `off` (or `0`)
/// turns it off, on Android too. Unset (or anything else): on under
/// Android, off elsewhere. Read once, by [`touch_shell`].
pub const TOUCH_SHELL_LEVER: &str = "MERCS_TOUCH_SHELL";

/// Whether a [`TOUCH_SHELL_LEVER`] word turns the touch shell on, on a
/// platform whose default is `android`.
#[must_use]
pub fn shell_from(word: Option<&str>, android: bool) -> bool {
    match word.map(|w| w.trim().to_ascii_lowercase()).as_deref() {
        Some("on" | "1") => true,
        Some("off" | "0") => false,
        _ => android,
    }
}

/// **The touch switch** the touch lanes ask: true on Android, or with
/// [`TOUCH_SHELL_LEVER`]`=on`. A [`super::UiHost`] made while it is on
/// takes touch input; a host that also asks for
/// [`super::UiHost::with_touch_frame`] lays out on the fit frame.
#[must_use]
pub fn touch_shell() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        shell_from(
            std::env::var(TOUCH_SHELL_LEVER).ok().as_deref(),
            cfg!(target_os = "android"),
        )
    })
}

/// The kit's frame in layout units (`touch.frame`, touch-kit-a.md).
pub const FRAME: egui::Vec2 = egui::vec2(960.0, 440.0);

/// The kit's design target, in units (`touch.target.min`).
pub const TARGET: f32 = 48.0;

/// **The floor a [`TARGET`] never goes under**, in dp: the fit rule's
/// scale is raised to keep it, and the frame then no longer fits.
pub const TARGET_FLOOR_DP: f32 = 44.0;

/// How far a finger may wander, in points, and still tap: egui's 6 suits
/// a mouse; at the fit frame a point is about a dp and Android's own slop
/// is about 8 dp.
pub const CLICK_SLOP: f32 = 8.0;

/// How long a finger may rest, in seconds, and still tap (egui's is 0.8).
pub const CLICK_SECONDS: f64 = 1.0;

/// **The fit rule**: pixels per point for a frame of `size` pixels on a
/// display of `density` pixels per dp (winit's scale factor; Android's
/// density). `min(w / 960, h / 440)`, so the whole frame shows and the
/// longer side's slack is the page's (a wider display gets side margin, a
/// narrower one more height), raised where it would put a [`TARGET`]
/// under [`TARGET_FLOOR_DP`]: on such a display the frame is cut at the
/// right and the bottom rather than its targets shrunk.
#[must_use]
pub fn fit_scale(size: (u32, u32), frame: egui::Vec2, density: f32) -> f32 {
    let fit = (size.0 as f32 / frame.x).min(size.1 as f32 / frame.y);
    let floor = density.max(0.0) * TARGET_FLOOR_DP / TARGET;
    fit.max(floor).max(f32::MIN_POSITIVE)
}

/// **Where a batch is cut so a tap shows pressed**: the first primary
/// release that follows a primary press in the same batch. The release and
/// everything after it wait one run, so one pass sees the finger down.
/// `None` when nothing need wait.
#[must_use]
pub fn held_from(events: &[egui::Event]) -> Option<usize> {
    let primary = |e: &egui::Event, down: bool| {
        matches!(
            e,
            egui::Event::PointerButton {
                button: egui::PointerButton::Primary,
                pressed,
                ..
            } if *pressed == down
        )
    };
    let press = events.iter().position(|e| primary(e, true))?;
    events[press..]
        .iter()
        .position(|e| primary(e, false))
        .map(|release| press + release)
}

/// **A touch as the toolkit's pointer events**, at `pos` in points. The
/// primary finger is `finger`: the first down while none is; any other
/// finger gives nothing.
pub(super) fn pointer_events(
    finger: &mut Option<u64>,
    touch: &Touch,
    pos: egui::Pos2,
    modifiers: egui::Modifiers,
) -> Vec<egui::Event> {
    let button = |pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers,
    };
    match touch.phase {
        TouchPhase::Started if finger.is_none() => {
            *finger = Some(touch.id);
            vec![egui::Event::PointerMoved(pos), button(true)]
        }
        TouchPhase::Moved if *finger == Some(touch.id) => vec![egui::Event::PointerMoved(pos)],
        TouchPhase::Ended | TouchPhase::Cancelled if *finger == Some(touch.id) => {
            *finger = None;
            // A cancelled tap must release the press without activating its
            // target (in particular, without handing a URL to the browser).
            let mut events = Vec::new();
            if touch.phase == TouchPhase::Cancelled {
                events.push(egui::Event::PointerMoved(
                    pos + egui::vec2(2. * CLICK_SLOP + 1., 0.),
                ));
            }
            events.extend([button(false), egui::Event::PointerGone]);
            events
        }
        _ => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::super::UiHost;
    use super::*;
    use winit::event::WindowEvent;

    /// The owner's phone: 2772 x 1272 px at density 3.0.
    const PHONE: (u32, u32) = (2772, 1272);

    fn touch(phase: TouchPhase, id: u64, at: egui::Pos2) -> WindowEvent {
        WindowEvent::Touch(Touch {
            device_id: winit::event::DeviceId::dummy(),
            phase,
            location: winit::dpi::PhysicalPosition::new(f64::from(at.x), f64::from(at.y)),
            force: None,
            id,
        })
    }

    /// A touch host as the shell makes one on the phone.
    fn phone_host() -> UiHost {
        let mut host = UiHost::new();
        host.set_reference_height(1080.0);
        host.set_touch(true);
        host.set_display_density(3.0);
        host.fit_touch_frame();
        host
    }

    /// A column of three buttons; their rects in points, which were
    /// clicked, and which were pressed (`is_pointer_button_down_on`, what a
    /// pressed look reads).
    #[derive(Default)]
    struct Column {
        rects: Vec<egui::Rect>,
        clicked: Vec<usize>,
        pressed: Vec<usize>,
    }

    fn column_of_buttons(host: &mut UiHost) -> Column {
        let mut out = Column::default();
        host.run(PHONE, |context| {
            egui::CentralPanel::default().show(context, |ui| {
                for (n, label) in ["CAREER", "MERCNET", "OPTIONS"].into_iter().enumerate() {
                    let response = ui.add_sized(
                        [200.0, TARGET],
                        egui::Button::new(label).sense(egui::Sense::click()),
                    );
                    out.rects.push(response.rect);
                    if response.clicked() {
                        out.clicked.push(n);
                    }
                    if response.is_pointer_button_down_on() {
                        out.pressed.push(n);
                    }
                }
            });
        });
        out
    }

    /// Points to the window's pixels at the host's last scale.
    fn px(host: &UiHost, at: egui::Pos2) -> egui::Pos2 {
        (at.to_vec2() * host.scale()).to_pos2()
    }

    /// **A finger tapping a button clicks it**, and the button shows
    /// pressed while the finger is down; across separate runs, as a slow
    /// tap arrives.
    #[test]
    fn a_tap_clicks_a_button() {
        let mut host = phone_host();
        column_of_buttons(&mut host);
        let laid = column_of_buttons(&mut host);
        let at = px(&host, laid.rects[1].center());
        assert!(host.window_event(&touch(TouchPhase::Started, 7, at)));
        let down = column_of_buttons(&mut host);
        assert_eq!(down.clicked, Vec::<usize>::new());
        let held = column_of_buttons(&mut host);
        assert_eq!(held.pressed, vec![1], "pressed while the finger rests");
        assert!(host.window_event(&touch(TouchPhase::Ended, 7, at)));
        let up = column_of_buttons(&mut host);
        assert_eq!(up.clicked, vec![1]);
        assert_eq!(up.pressed, Vec::<usize>::new());
    }

    /// **A tap whose press and release land between two runs** clicks one
    /// run later and shows pressed on the run between. The control: egui
    /// 0.32 fed the same events in one batch, unheld, clicks too, but no
    /// pass ever sees the button pressed, which is what the hold is for.
    #[test]
    fn a_tap_in_one_batch_shows_pressed_then_clicks() {
        let mut host = phone_host();
        column_of_buttons(&mut host);
        let laid = column_of_buttons(&mut host);
        let at = px(&host, laid.rects[2].center());
        host.window_event(&touch(TouchPhase::Started, 3, at));
        host.window_event(&touch(TouchPhase::Ended, 3, at));
        let first = column_of_buttons(&mut host);
        assert!(host.has_input(), "the release waits for the next run");
        let second = column_of_buttons(&mut host);
        assert!(!host.has_input());
        assert_eq!(
            (first.pressed, first.clicked, second.clicked),
            (vec![2], Vec::new(), vec![2]),
            "pressed on one run, clicked on the next"
        );

        // The control: a host with touch off, fed the same pointer events
        // in one batch as a platform would.
        let mut plain = UiHost::new();
        plain.set_reference_height(1080.0);
        column_of_buttons(&mut plain);
        let laid = column_of_buttons(&mut plain);
        let pos = laid.rects[2].center();
        let button = |pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::default(),
        };
        for event in [
            egui::Event::PointerMoved(pos),
            button(true),
            button(false),
            egui::Event::PointerGone,
        ] {
            plain.push_event(event);
        }
        let once = column_of_buttons(&mut plain);
        let after = column_of_buttons(&mut plain);
        assert_eq!(once.clicked, vec![2], "egui clicks an unheld one-batch tap");
        assert!(
            once.pressed.is_empty() && after.pressed.is_empty(),
            "but never shows it pressed"
        );
    }

    /// A list of rows taller than its pane; the scroll offset, and which
    /// row clicked or showed pressed.
    fn list(host: &mut UiHost, rows: &mut Vec<egui::Rect>) -> (f32, Column) {
        let mut out = Column::default();
        let mut offset = 0.0;
        rows.clear();
        host.run(PHONE, |context| {
            egui::CentralPanel::default().show(context, |ui| {
                let shown = egui::ScrollArea::vertical()
                    .max_height(240.0)
                    .show(ui, |ui| {
                        for n in 0..30 {
                            let response = ui.add_sized(
                                [400.0, TARGET],
                                egui::Button::new(format!("ROW {n}")).sense(egui::Sense::click()),
                            );
                            rows.push(response.rect);
                            if response.clicked() {
                                out.clicked.push(n);
                            }
                            if response.is_pointer_button_down_on() {
                                out.pressed.push(n);
                            }
                        }
                    });
                offset = shown.state.offset.y;
            });
        });
        (offset, out)
    }

    /// **A finger dragged up a list scrolls it**, clicks nothing, and the
    /// row it started on stops being pressed as soon as the finger has
    /// moved past the slop: egui drops the press itself, so a pressed tint
    /// does not stay lit through a scroll.
    #[test]
    fn a_drag_scrolls_a_list_and_drops_the_press() {
        let mut host = phone_host();
        let mut rows = Vec::new();
        list(&mut host, &mut rows);
        list(&mut host, &mut rows);
        let start = rows[2].center();
        host.window_event(&touch(TouchPhase::Started, 1, px(&host, start)));
        list(&mut host, &mut rows);
        let (_, resting) = list(&mut host, &mut rows);
        assert_eq!(resting.pressed, vec![2], "pressed under a resting finger");
        // Within the slop the press holds; past it, it goes.
        host.window_event(&touch(
            TouchPhase::Moved,
            1,
            px(&host, start - egui::vec2(0.0, CLICK_SLOP - 2.0)),
        ));
        let (_, within) = list(&mut host, &mut rows);
        assert_eq!(within.pressed, vec![2], "still a tap within the slop");
        let mut during = Column::default();
        for step in 1..=10 {
            let at = start - egui::vec2(0.0, 12.0 * step as f32);
            host.window_event(&touch(TouchPhase::Moved, 1, px(&host, at)));
            let (_, seen) = list(&mut host, &mut rows);
            during.pressed.extend(seen.pressed);
            during.clicked.extend(seen.clicked);
        }
        let last = start - egui::vec2(0.0, 120.0);
        host.window_event(&touch(TouchPhase::Ended, 1, px(&host, last)));
        let (offset, up) = list(&mut host, &mut rows);
        let (settled, _) = list(&mut host, &mut rows);
        assert!(
            offset > 60.0 && settled >= offset - 1.0,
            "the list scrolled with the finger: {offset}, then {settled}"
        );
        assert_eq!(
            during.pressed,
            Vec::<usize>::new(),
            "no row pressed once the finger moves past the slop"
        );
        assert!(
            during.clicked.is_empty() && up.clicked.is_empty(),
            "a scroll is no tap"
        );
    }

    #[test]
    fn about_link_needs_a_deliberate_tap() {
        // Inspect the output command before platform dispatch. No browser is started.
        let host = phone_host();
        let ctx = host.context();
        ctx.data_mut(|d| d.insert_temp(egui::Id::new(kit::FITTED), true));
        let mut finger = None;
        let mut frame = |phase: Option<TouchPhase>, at| {
            let mut input = egui::RawInput::default();
            if let Some(phase) = phase {
                let WindowEvent::Touch(t) = touch(phase, 1, at) else {
                    unreachable!()
                };
                input.events = pointer_events(&mut finger, &t, at, Default::default());
            }
            let mut link = egui::Rect::NOTHING;
            let output = ctx.run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    link = super::super::about_credits(ui, |s| egui::RichText::new(s)).rect;
                });
            });
            let urls: Vec<_> = output
                .platform_output
                .commands
                .into_iter()
                .filter_map(|cmd| {
                    if let egui::OutputCommand::OpenUrl(url) = cmd {
                        Some(url.url)
                    } else {
                        None
                    }
                })
                .collect();
            (link, urls)
        };
        let (link, urls) = frame(None, egui::Pos2::ZERO);
        assert!(urls.is_empty() && link.height() >= TARGET);
        let at = link.center();
        use TouchPhase::*;
        for phase in [Started, Cancelled, Started] {
            assert!(frame(Some(phase), at).1.is_empty());
        }
        let moved = at + egui::vec2(0., 40.);
        assert!(frame(Some(Moved), moved).1.is_empty());
        assert!(frame(Some(Ended), moved).1.is_empty());
        assert!(frame(Some(Started), at).1.is_empty());
        assert_eq!(frame(Some(Ended), at).1, [mercs_shell::about::WEBSITE]);
        assert!(frame(None, at).1.is_empty());
    }

    /// **A second finger is ignored** while the first is down, and its
    /// lifting releases nothing.
    #[test]
    fn a_second_finger_is_ignored() {
        let mut host = phone_host();
        column_of_buttons(&mut host);
        let laid = column_of_buttons(&mut host);
        let first = px(&host, laid.rects[0].center());
        let second = px(&host, laid.rects[2].center());
        host.window_event(&touch(TouchPhase::Started, 1, first));
        column_of_buttons(&mut host);
        host.window_event(&touch(TouchPhase::Started, 2, second));
        host.window_event(&touch(TouchPhase::Ended, 2, second));
        assert!(!host.has_input(), "the second finger gives no events");
        host.window_event(&touch(TouchPhase::Ended, 1, first));
        let up = column_of_buttons(&mut host);
        assert_eq!(up.clicked, vec![0]);
    }

    /// **The fit rule's table**: the owner's phone, a common 20:9 phone
    /// where the 44 dp floor holds the scale, a 16:10 tablet, and the
    /// desktop at the phone's size.
    #[test]
    fn the_fit_rule_on_four_displays() {
        // (size, density, pixels per point, points shown, dp per 48 target)
        let cases = [
            (PHONE, 3.0, 2.8875, (960.0, 440.5), 46.2),
            ((2400, 1080), 2.75, 2.5208, (952.1, 428.4), 44.0),
            ((1920, 1200), 2.0, 2.0, (960.0, 600.0), 48.0),
            (PHONE, 1.0, 2.8875, (960.0, 440.5), 138.6),
        ];
        for (size, density, scale, shown, target) in cases {
            let ppp = fit_scale(size, FRAME, density);
            let points = (size.0 as f32 / ppp, size.1 as f32 / ppp);
            let dp = TARGET * ppp / density;
            assert!((ppp - scale).abs() < 1e-3, "{size:?} at {density}: {ppp}");
            assert!(
                (points.0 - shown.0).abs() < 0.1 && (points.1 - shown.1).abs() < 0.1,
                "{size:?}: {points:?}"
            );
            assert!((dp - target).abs() < 0.1, "{size:?}: {dp} dp");
            assert!(dp >= TARGET_FLOOR_DP - 1e-3);
        }
        // The host lays out on it.
        let mut host = phone_host();
        let mut screen = egui::Rect::NOTHING;
        host.run(PHONE, |context| screen = context.screen_rect());
        assert!((host.scale() - 2.8875).abs() < 1e-4);
        assert!((screen.width() - 960.0).abs() < 0.01, "{screen:?}");
    }

    /// **The desktop's default is today's**: touch off, a finger is not
    /// the toolkit's, the scale is the reference height's, the slop egui's.
    #[test]
    fn the_desktop_default_is_unchanged() {
        assert!(!shell_from(None, false));
        assert!(shell_from(None, true));
        assert!(shell_from(Some("on"), false));
        assert!(shell_from(Some(" ON "), false));
        assert!(!shell_from(Some("off"), true));
        assert!(!shell_from(Some("0"), true));
        assert!(!shell_from(Some("yes"), false));
        let mut host = UiHost::new();
        host.set_touch(false);
        host.set_reference_height(1080.0);
        host.fit_touch_frame();
        host.set_display_density(3.0);
        assert!(!host.window_event(&touch(TouchPhase::Started, 1, egui::pos2(10.0, 10.0))));
        assert!(!host.has_input());
        host.run(PHONE, |context| {
            let slop = context.options(|o| o.input_options.max_click_dist);
            assert_eq!(slop, 6.0);
        });
        assert_eq!(host.scale(), 1272.0 / 1080.0);
        let mut touch_host = phone_host();
        touch_host.run(PHONE, |context| {
            assert_eq!(
                context.options(|o| o.input_options.max_click_dist),
                CLICK_SLOP
            );
        });
    }

    #[test]
    fn a_batch_is_cut_at_a_tap_release() {
        let pos = egui::pos2(1.0, 1.0);
        let button = |pressed, button| egui::Event::PointerButton {
            pos,
            button,
            pressed,
            modifiers: egui::Modifiers::default(),
        };
        let primary = egui::PointerButton::Primary;
        let tap = [
            egui::Event::PointerMoved(pos),
            button(true, primary),
            button(false, primary),
            egui::Event::PointerGone,
        ];
        assert_eq!(held_from(&tap), Some(2));
        assert_eq!(held_from(&tap[2..]), None, "a lone release goes at once");
        assert_eq!(held_from(&tap[..2]), None);
        let secondary = [
            button(true, egui::PointerButton::Secondary),
            button(false, egui::PointerButton::Secondary),
        ];
        assert_eq!(held_from(&secondary), None);
    }
}
