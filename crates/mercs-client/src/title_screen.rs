// **The title screen**: the wordmark and the menu, floating over the dark
// smoke down the left of the owner's background.
//
// Nothing here is recovered: the original's title is a movie. The placement
// is the owner's (2026-09-24): the menu on the far left, over the smoke,
// which stays below a seventh of full brightness across the image's left
// third, so it needs only a light scrim to hold at other aspect ratios.
//
// **The motion is this project's own**, asked for by the owner the same day:
//
// - the column arrives: the wordmark, the line under it and then each button
//   slide in from the left in turn;
// - a button under the pointer, or holding the pad's focus, lights: an amber
//   sweep from its left edge, a thicker accent bar, its label stepping right
//   and a chevron arriving at its end;
// - a pressed button flashes amber and throws a ring, and **its action waits
//   for that to play out** ([`PRESS_SECONDS`]) with the rest of the menu
//   dimmed and deaf, so one press is one action.
//
// **The menu's pages open beside it** (the owner's choice, 2026-09-24): the
// new career, the saves and the options draw as a glass [`Pane`] to the
// column's right, over the same smoke. The column stays, dimmed, with the
// button that opened the page held lit and a line run from it to the page.
// A page slides in from behind the column and fades up; closed, its glass
// slides back and fades. The column stays live, so another button changes
// the page without going back first.
//
// The screen self-test sets [`STILL`], which draws every animation at its end
// and acts on a press at once, so its pictures and any driver of the title
// stay deterministic.

use super::*;

/// What a title button does, handed back once its press has played out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Choice {
    Commander,
    Mercenary,
    Load,
    Bridge,
    InstantAction,
    /// On the menu ahead of the mode itself, by the owner's word
    /// (2026-09-25); since ADR 0141 it opens the MULTIPLAYER page
    /// (`net_shell`): the LAN's games, a direct connect, callsign and Mech.
    Multiplayer,
    Options,
    Quit,
    /// Escape, with a page open and no name being typed in it: close the
    /// page. The pad's B goes to the shell directly and never arrives here.
    Close,
}

/// A page open beside the column.
pub(super) struct Pane<'a> {
    /// The column's button that opened it, held lit.
    pub marked: Choice,
    pub heading: &'a str,
    /// The line under the heading, in the wordmark's strap style.
    pub strap: &'a str,
    /// Take the menu's whole place, out to the screen's edges, for the
    /// Controls page, which needs the career frame's room. The wordmark and
    /// the column are hidden until the page closes.
    pub wide: bool,
    /// Put the focus on the page's first control when it arrives, however it
    /// was opened: the new career's name field, to type into at once. Other
    /// pages take it only from a focused column, which is a pad or a
    /// keyboard, since a lit control is what a focused one looks like.
    pub take_focus: bool,
    /// **The page draws its own panel across the whole screen** (Layout B's
    /// boards, item 31): the title gives it no glass, heading, strap or
    /// footer, and calls it once, as [`Part::Body`], with the whole screen.
    pub board: bool,
    /// **The page fits itself to the body's height** (the saves, whose
    /// list scrolls in its own area and keeps what is under it in view):
    /// the title gives the body its whole height and does not scroll it.
    pub fits: bool,
    /// Draw one part of the page into the pane.
    pub draw: &'a mut dyn FnMut(&mut egui::Ui, Part),
}

/// The two parts of a page: the body scrolls, and the footer stays in view
/// under it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Part {
    Body,
    Footer,
}

/// The context flag that holds the title still (see the module's header).
pub(crate) const STILL: &str = "title-still";
/// The context flag the shell sets while the device draws the title's live
/// backdrop, so the title leaves its still out and the scene shows through.
pub(crate) const LIVE: &str = "title-live";
/// The context flag the title sets when it drew, so the shell knows to draw
/// the backdrop under it.
pub(crate) const SHOWN: &str = "title-shown";

/// How long the column takes to arrive, per item, and the step between items.
const ENTRY_SECONDS: f64 = 0.42;
const ENTRY_STAGGER: f64 = 0.05;
/// How far an arriving item travels.
const ENTRY_TRAVEL: f32 = 48.0;
/// How long a button takes to light, and to go out again.
const HOVER_SECONDS: f32 = 0.14;
/// How long a press plays before its action is taken.
const PRESS_SECONDS: f64 = 0.26;
/// How long a page takes to arrive, and its glass to leave.
const PANE_SECONDS: f64 = 0.32;
const PANE_CLOSE_SECONDS: f64 = 0.2;
/// How far an arriving page travels.
const PANE_TRAVEL: f32 = 40.0;
/// The gap between the wordmark and a page, the page's widest, and its
/// margins.
const PANE_GAP: f32 = 48.0;
const PANE_WIDTH: f32 = 920.0;
const PANE_MARGIN: f32 = 36.0;
/// How far the column dims while a page is open.
const PANE_COLUMN_DIM: f32 = 0.55;

/// The column's measures, in points of the 1080-high reference frame.
const COLUMN_WIDTH: f32 = 380.0;
const WORDMARK_WIDTH: f32 = 440.0;
const BUTTON_HEIGHT: f32 = 50.0;
const BUTTON_GAP: f32 = 10.0;
const BUTTON_TEXT_SIZE: f32 = 21.0;
const LABEL_INSET: f32 = 26.0;
/// How far a lit label steps right.
const LABEL_STEP: f32 = 12.0;

/// **The column's measures**: the desktop's, in points of the 1080-high
/// frame, or the touch kit's (board 1b, `touch-board-1b.md`, decisions 1
/// and 2), in units of the fit frame. Picked by `ui::touch::kit::fitted`.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Measures {
    touch: bool,
    column_width: f32,
    button_height: f32,
    button_gap: f32,
    text_size: f32,
    label_inset: f32,
    label_step: f32,
    /// Where the lit chevron stands in from the button's right.
    chevron_in: f32,
    /// The page's margin inside its glass, the heading's size and the
    /// strap's, and the footer's height under the body.
    pane_margin: f32,
    heading_size: f32,
    strap_size: f32,
    footer: f32,
}

const DESKTOP: Measures = Measures {
    touch: false,
    column_width: COLUMN_WIDTH,
    button_height: BUTTON_HEIGHT,
    button_gap: BUTTON_GAP,
    text_size: BUTTON_TEXT_SIZE,
    label_inset: LABEL_INSET,
    label_step: LABEL_STEP,
    chevron_in: 24.0,
    pane_margin: PANE_MARGIN,
    heading_size: 30.0,
    strap_size: 13.0,
    footer: BUTTON_HEIGHT + 34.0,
};

/// **The touch title** (board 1b): a 272-wide column at x 24, 48-high rows
/// on a 56 pitch from y 28, OPTIONS and QUIT sharing the last row (132
/// each); the wordmark right of it (576 x 132 at x 360, y 28); a page
/// beside it 616 x 408 at x 320, y 16 (the wordmark hidden under it).
const TOUCH: Measures = Measures {
    touch: true,
    column_width: 272.0,
    button_height: 48.0,
    button_gap: 8.0,
    text_size: 18.0,
    label_inset: 16.0,
    label_step: 6.0,
    chevron_in: 16.0,
    pane_margin: 16.0,
    heading_size: 22.0,
    strap_size: 12.0,
    footer: 80.0,
};

/// The touch title's places on the board (units of the fit frame).
mod board {
    /// The column's left, its first row's top, and the row pitch.
    pub const LEFT: f32 = 24.0;
    pub const TOP: f32 = 28.0;
    pub const PITCH: f32 = 56.0;
    /// OPTIONS and QUIT: 132 wide each, QUIT at x 164.
    pub const SHARED_WIDTH: f32 = 132.0;
    pub const QUIT_LEFT: f32 = 164.0;
    /// The wordmark's box.
    pub const MARK: [f32; 4] = [360.0, 28.0, 576.0, 132.0];
    /// The page beside the column, and a wide page's (all but the edge).
    pub const PANE: [f32; 4] = [320.0, 16.0, 616.0, 408.0];
    pub const PANE_WIDE: [f32; 4] = [16.0, 16.0, 928.0, 408.0];
    /// The scrim's reach.
    pub const SCRIM: f32 = 320.0;
}

/// **A touch title button's place** on the board, for entry `index` of
/// `count`: one row each down the column, OPTIONS and QUIT (the last two)
/// side by side on the last row. In units of the fit frame's column.
fn touch_place(index: usize, count: usize) -> [f32; 4] {
    let shared = count.saturating_sub(2);
    let row = index.min(shared) as f32;
    let y = board::TOP + row * board::PITCH;
    if index < shared {
        [board::LEFT, y, TOUCH.column_width, TOUCH.button_height]
    } else if index == shared {
        [board::LEFT, y, board::SHARED_WIDTH, TOUCH.button_height]
    } else {
        [board::QUIT_LEFT, y, board::SHARED_WIDTH, TOUCH.button_height]
    }
}

/// A press in flight: the button, and when it was pressed.
#[derive(Clone, Copy)]
struct Press {
    choice: Choice,
    at: f64,
}

/// One entry in the menu.
struct Entry {
    choice: Choice,
    text: &'static str,
    /// The first entry: amber at rest rather than white.
    lead: bool,
}

/// Draw the title, with `pane` open beside it, returning the choice whose
/// press finished this frame.
pub(super) fn draw(
    context: &egui::Context,
    title: &mercs_shell::shell::TitleView,
    notice: &Option<String>,
    mut pane: Option<Pane<'_>>,
) -> Option<Choice> {
    let still = context
        .data(|d| d.get_temp::<bool>(egui::Id::new(STILL)))
        .unwrap_or(false);
    let now = context.input(|i| i.time);
    let mut arrived = arrival(context, now);
    // A wide page takes the whole of the menu's place, wordmark and all, and
    // the menu arrives again as it closes.
    let wide = pane.as_ref().is_some_and(|p| p.wide);
    let (was_wide, arrived_at) = (egui::Id::new("title-wide"), egui::Id::new("title-arrived"));
    if !wide && context.data(|d| d.get_temp::<bool>(was_wide)).unwrap_or(false) {
        arrived = now;
        context.data_mut(|d| d.insert_temp(arrived_at, now));
    }
    context.data_mut(|d| d.insert_temp(was_wide, wide));
    let press_id = egui::Id::new("title-press");
    let mut press = context.data(|d| d.get_temp::<Press>(press_id));
    let mut chosen = None;
    if let Some(held) = press.filter(|held| now - held.at >= PRESS_SECONDS) {
        chosen = Some(held.choice);
        press = None;
        context.data_mut(|d| d.remove::<Press>(press_id));
    }
    // Escape closes the page, but only leaves a field being typed in. The
    // toolkit has already dropped the focus by now, so this asks whether the
    // last pass left a text field open.
    let typing = egui::Id::new("title-typing");
    if pane.is_some()
        && chosen.is_none()
        && !context.data(|d| d.get_temp::<bool>(typing)).unwrap_or(false)
        && context.input(|i| i.key_pressed(egui::Key::Escape))
    {
        chosen = Some(Choice::Close);
    }
    let marked = pane.as_ref().map(|p| p.marked);

    let entries = entries(title);
    let m = if ui::touch::kit::fitted(context) {
        TOUCH
    } else {
        DESKTOP
    };
    let kit_frame = ui::touch::kit::Frame::of(context);
    let mut moving = false;
    egui::CentralPanel::default()
        .frame(egui::Frame::NONE)
        .show(context, |ui| {
            let screen = context.screen_rect();
            let painter = ui.painter().clone();
            // The still, unless the device is drawing the live scene under
            // this layer (`crate::title_scene`).
            if !context.data(|d| d.get_temp::<bool>(egui::Id::new(LIVE))).unwrap_or(false) {
                crate::branding::paint_title_background(context, &painter, screen);
            }
            context.data_mut(|d| d.insert_temp(egui::Id::new(SHOWN), true));

            let left = if m.touch {
                kit_frame.at(board::LEFT, 0.0).x
            } else {
                screen.left() + (screen.width() * 0.06).clamp(48.0, 140.0)
            };
            scrim(
                &painter,
                screen,
                if m.touch {
                    kit_frame.at(board::SCRIM, 0.0).x
                } else {
                    left + COLUMN_WIDTH + 320.0
                },
            );

            // The column's height, to centre it a little above the middle.
            let lettering = crate::branding::wordmark_lettering(context);
            let wordmark_height = lettering
                .as_ref()
                .map_or(BUTTON_TEXT_SIZE * 2.0, |(_, _, size)| {
                    WORDMARK_WIDTH * size.y / size.x
                });
            let buttons = entries.len() as f32 * (BUTTON_HEIGHT + BUTTON_GAP) - BUTTON_GAP;
            let column = wordmark_height + 18.0 + 16.0 + 56.0 + buttons;
            let mut y = (screen.center().y - column * 0.5 - 24.0).max(screen.top() + 48.0);
            let column_top = y;
            // **The touch title's wordmark** fills its box's width, the
            // strap under it, the pair centred in the box's height.
            let [mark_x, mark_y, mark_w, mark_h] = board::MARK;
            let touch_mark_height = lettering
                .as_ref()
                .map_or(m.text_size * 2.0, |(_, _, size)| mark_w * size.y / size.x)
                .min(mark_h - 30.0);
            let touch_mark_top = mark_y + (mark_h - touch_mark_height - 10.0 - m.strap_size) * 0.5;
            // Where the marked button's line leaves the column.
            let mut marked_at = None;

            // The wordmark, then the line under it.
            let step = |order: usize| {
                if wide {
                    0.0
                } else if still {
                    1.0
                } else {
                    let t = (now - arrived - order as f64 * ENTRY_STAGGER) / ENTRY_SECONDS;
                    ease_out(t.clamp(0.0, 1.0) as f32)
                }
            };
            // On touch the page beside the column covers the wordmark's
            // place: the wordmark and its strap give way (board 1b).
            let mark_gone = m.touch && pane.is_some();
            let shown = if mark_gone { 0.0 } else { step(0) };
            let slide = (1.0 - shown) * -ENTRY_TRAVEL;
            let mark = if m.touch {
                let width = lettering.as_ref().map_or(mark_w, |(_, _, size)| {
                    touch_mark_height * size.x / size.y
                });
                kit_frame
                    .rect(mark_x, touch_mark_top, width, touch_mark_height)
                    .translate(egui::vec2(slide, 0.0))
            } else {
                egui::Rect::from_min_size(
                    egui::pos2(left + slide, y),
                    egui::vec2(WORDMARK_WIDTH, wordmark_height),
                )
            };
            match &lettering {
                Some((texture, uv, _)) => {
                    painter.image(
                        texture.id(),
                        mark,
                        *uv,
                        mercs_addons::active().ok().and_then(|a|a.tint("title.tint"))
                            .map_or(egui::Color32::WHITE,|[r,g,b]|egui::Color32::from_rgb(r,g,b))
                            .gamma_multiply(shown),
                    );
                }
                None => {
                    let galley = tracked(&painter, "OPENMERCS", 44.0, 0.06, true);
                    painter.galley(mark.min, galley, ink(palette::AMBER, shown));
                }
            }
            y += wordmark_height + 18.0;
            let shown = if mark_gone { 0.0 } else { step(1) };
            let galley = tracked(
                &painter,
                "MECHWARRIOR 2: MERCENARIES, REBUILT",
                m.strap_size,
                0.16,
                false,
            );
            let strap_at = if m.touch {
                kit_frame.at(mark_x, touch_mark_top + touch_mark_height + 10.0)
            } else {
                egui::pos2(left, y)
            };
            painter.galley(
                strap_at + egui::vec2((1.0 - shown) * -ENTRY_TRAVEL, 0.0),
                galley,
                ink(palette::TEXT_MUTED, shown),
            );
            y += 16.0 + 56.0;
            // On touch the column hangs from the board's first row, and
            // its rail runs down the rows it has.
            let buttons = if m.touch {
                y = kit_frame.at(0.0, board::TOP).y;
                let rows = entries.len().saturating_sub(1) as f32;
                rows * board::PITCH - (board::PITCH - TOUCH.button_height)
            } else {
                buttons
            };

            // The rail the buttons hang from.
            let rail_shown = step(2);
            painter.rect_filled(
                egui::Rect::from_min_max(
                    egui::pos2(left - 14.0, y),
                    egui::pos2(left - 12.0, y + buttons * rail_shown),
                ),
                0.0,
                ink(palette::AMBER_DIM, 0.45 * rail_shown),
            );

            for (index, entry) in entries.iter().enumerate() {
                if wide {
                    break;
                }
                let shown = step(2 + index);
                let place = if m.touch {
                    let [x, top, w, h] = touch_place(index, entries.len());
                    kit_frame.rect(x, top, w, h)
                } else {
                    egui::Rect::from_min_size(
                        egui::pos2(left, y),
                        egui::vec2(COLUMN_WIDTH, BUTTON_HEIGHT),
                    )
                };
                y = place.bottom() + m.button_gap;
                let id = egui::Id::new(("title-button", entry.choice as u8));
                let deaf = press.is_some() || chosen.is_some();
                let sense = if deaf {
                    egui::Sense::hover()
                } else {
                    egui::Sense::click()
                };
                let response = ui::follow_focus(ui.interact(place, id, sense))
                    .on_hover_cursor(egui::CursorIcon::PointingHand);
                response.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::WidgetType::Button, true, entry.text)
                });
                let pressed_here = press.filter(|p| p.choice == entry.choice);
                let is_marked = marked == Some(entry.choice);
                if is_marked {
                    marked_at = Some(place.right_center());
                }
                let pointed = !deaf && (response.hovered() || response.has_focus());
                let hot = pressed_here.is_some() || pointed || (is_marked && press.is_none());
                let lit = if still {
                    f32::from(u8::from(hot))
                } else {
                    context.animate_bool_with_time(id.with("lit"), hot, HOVER_SECONDS)
                };
                if !deaf && response.clicked() {
                    if still {
                        chosen = Some(entry.choice);
                    } else {
                        press = Some(Press {
                            choice: entry.choice,
                            at: now,
                        });
                        context.data_mut(|d| d.insert_temp(press_id, press.unwrap()));
                    }
                }
                let flash =
                    pressed_here.map(|p| ((now - p.at) / PRESS_SECONDS).clamp(0.0, 1.0) as f32);
                let dim = if press.is_some() && flash.is_none() {
                    0.4
                } else if pane.is_some() && !is_marked && !pointed {
                    PANE_COLUMN_DIM
                } else {
                    1.0
                };
                paint_button(
                    &painter,
                    place.translate(egui::vec2((1.0 - shown) * -ENTRY_TRAVEL, 0.0)),
                    entry,
                    &m,
                    shown * dim,
                    lit,
                    flash,
                );
                // The kit's outside ring on the pad's focus, on touch.
                if m.touch && response.has_focus() && !deaf {
                    ui::touch::kit::ring(&painter, place, ui::touch::kit::Ring::Outside);
                }
                moving |= shown < 1.0 || (lit > 0.0 && lit < 1.0);
            }

            let pane_on = |[x, top, w, h]: [f32; 4]| kit_frame.rect(x, top, w, h);
            let space = if m.touch {
                pane_on(if wide { board::PANE_WIDE } else { board::PANE })
            } else {
                egui::Rect::from_min_max(
                if wide {
                    egui::pos2(left, screen.top() + 48.0)
                } else {
                    egui::pos2(left + WORDMARK_WIDTH.max(COLUMN_WIDTH) + PANE_GAP, column_top)
                },
                egui::pos2(screen.right() - PANE_GAP, screen.bottom() - 48.0),
            )
            };
            if let Some(pane) = pane.as_mut() {
                moving |= draw_pane(ui, &painter, space, pane, &m, marked_at, still, now);
            } else {
                moving |= pane_leaving(context, &painter, still, now);
            }

            if let (Some(text), None) = (notice, &pane) {
                if m.touch {
                    // Under the wordmark: the column has no room below.
                    let galley = ui::touch::kit::text(
                        &painter,
                        text,
                        ui::touch::kit::size::BODY,
                        ui::touch::kit::Face::Body,
                        0.0,
                        Some(mark_w),
                    );
                    painter.galley(
                        kit_frame.at(mark_x, mark_y + mark_h + 12.0),
                        galley,
                        colour(palette::AMBER_BRIGHT),
                    );
                } else {
                let galley = painter.layout(
                    text.clone(),
                    ui::font_id(&type_ramp::BODY),
                    colour(palette::AMBER_BRIGHT),
                    COLUMN_WIDTH,
                );
                painter.galley(egui::pos2(left, y + 14.0), galley, egui::Color32::WHITE);
                }
            }
        });
    if !still && (moving || press.is_some()) {
        context.request_repaint();
    }
    // The touch keyboard up is a name being typed too (`crate::osk`).
    let open = context.output(|o| o.ime.is_some()) || crate::osk::is_open(context);
    context.data_mut(|d| d.insert_temp(typing, open));
    chosen
}

/// The menu for this title: LOAD CAREER says when there is nothing to load,
/// and BACK TO THE BRIDGE is there only with a career open.
fn entries(title: &mercs_shell::shell::TitleView) -> Vec<Entry> {
    let mut entries = vec![
        Entry {
            choice: Choice::Commander,
            text: "MERCENARY COMMANDER",
            lead: true,
        },
        Entry {
            choice: Choice::Mercenary,
            text: "MERCENARY",
            lead: false,
        },
        Entry {
            choice: Choice::Load,
            text: if title.has_saves {
                "LOAD CAREER"
            } else {
                "LOAD CAREER (none)"
            },
            lead: false,
        },
    ];
    if title.career_open {
        entries.push(Entry {
            choice: Choice::Bridge,
            text: "BACK TO THE BRIDGE",
            lead: false,
        });
    }
    for (choice, text) in [
        (Choice::InstantAction, "INSTANT ACTION"),
        (Choice::Multiplayer, "MULTIPLAYER"),
        (Choice::Options, "OPTIONS"),
        (Choice::Quit, "QUIT"),
    ] {
        entries.push(Entry {
            choice,
            text,
            lead: false,
        });
    }
    entries
}

/// When the title arrived: this pass, unless the previous pass drew it too.
/// Counted in passes rather than seconds, so a title that sat idle does not
/// arrive again, and one left and come back to does.
fn arrival(context: &egui::Context, now: f64) -> f64 {
    let pass = context.cumulative_pass_nr();
    let (seen, at) = (
        egui::Id::new("title-seen-pass"),
        egui::Id::new("title-arrived"),
    );
    let previous = context.data(|d| d.get_temp::<u64>(seen));
    let arrived = match context.data(|d| d.get_temp::<f64>(at)) {
        Some(arrived) if previous.is_some_and(|p| p + 1 >= pass) => arrived,
        _ => {
            // A press left over from a title that went away is not wanted.
            context.data_mut(|d| d.remove::<Press>(egui::Id::new("title-press")));
            now
        }
    };
    context.data_mut(|d| {
        d.insert_temp(seen, pass);
        d.insert_temp(at, arrived);
    });
    arrived
}

/// Draw the open page into `space`, beside the column, with a line from the
/// button that opened it; answer whether it is still arriving. Its footer
/// is the page's own, BACK at its left (board 1b's CLOSE: the shell's
/// pages already carry it).
#[allow(clippy::too_many_arguments)]
fn draw_pane(
    ui: &mut egui::Ui,
    painter: &egui::Painter,
    space: egui::Rect,
    pane: &mut Pane<'_>,
    m: &Measures,
    marked_at: Option<egui::Pos2>,
    still: bool,
    now: f64,
) -> bool {
    let context = ui.ctx().clone();
    let arrived = pane_arrival(&context, pane, now);
    let shown = if still {
        1.0
    } else {
        ease_out(((now - arrived) / PANE_SECONDS).clamp(0.0, 1.0) as f32)
    };
    if pane.board {
        let mut page = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(context.screen_rect())
                .layout(egui::Layout::top_down(egui::Align::Min))
                .id_salt(("title-board", pane.marked as u8)),
        );
        page.multiply_opacity(shown);
        (pane.draw)(&mut page, Part::Body);
        context.data_mut(|d| d.remove::<bool>(egui::Id::new(FOCUS_FIRST)));
        return shown < 1.0;
    }
    let width = if pane.wide {
        space.width()
    } else {
        space.width().min(PANE_WIDTH)
    };
    let outer = egui::Rect::from_min_size(
        space.min + egui::vec2((1.0 - shown) * -PANE_TRAVEL, 0.0),
        egui::vec2(width, space.height()),
    );
    if m.touch {
        draw_touch_pane(ui, painter, outer, pane, marked_at, shown);
        return shown < 1.0;
    }
    // The glass goes under the page, sized once the page is laid out.
    let glass = painter.add(egui::Shape::Noop);
    let inner = outer.shrink2(egui::vec2(m.pane_margin, m.pane_margin * 0.85));
    let mut page = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(inner)
            .layout(egui::Layout::top_down(egui::Align::Min))
            .id_salt(("title-pane", pane.marked as u8, pane.wide)),
    );
    page.multiply_opacity(shown);

    let heading = tracked(page.painter(), pane.heading, m.heading_size, 0.08, true);
    let (at, _) = page.allocate_exact_size(
        egui::vec2(inner.width(), heading.size().y),
        egui::Sense::hover(),
    );
    page.painter()
        .galley(at.min, heading, colour(palette::TEXT_TITLE));
    page.add_space(6.0);
    let strap = tracked(page.painter(), pane.strap, m.strap_size, 0.16, false);
    let (at, _) = page.allocate_exact_size(
        egui::vec2(inner.width(), strap.size().y),
        egui::Sense::hover(),
    );
    page.painter()
        .galley(at.min, strap, colour(palette::TEXT_MUTED));
    page.add_space(14.0);
    rule(&mut page);
    page.add_space(18.0);

    let footer = m.footer;
    let body = (inner.bottom() - page.cursor().top() - footer).max(BUTTON_HEIGHT);
    if pane.fits {
        page.allocate_ui_with_layout(
            egui::vec2(inner.width(), body),
            egui::Layout::top_down(egui::Align::Min),
            |ui| (pane.draw)(ui, Part::Body),
        );
    } else {
        egui::ScrollArea::vertical()
            .id_salt(("title-pane-body", pane.marked as u8, pane.wide))
            .max_height(body)
            .auto_shrink([false, true])
            .show(&mut page, |ui| (pane.draw)(ui, Part::Body));
    }
    page.add_space(14.0);
    rule(&mut page);
    page.add_space(18.0);
    page.allocate_ui_with_layout(
        egui::vec2(inner.width(), BUTTON_HEIGHT),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| (pane.draw)(ui, Part::Footer),
    );
    // Unclaimed, the flag must not wait for the next page.
    context.data_mut(|d| d.remove::<bool>(egui::Id::new(FOCUS_FIRST)));

    // Down to the page's end, and at least past the marked button, so its
    // line always meets the glass.
    let mut bottom = page.min_rect().bottom() + m.pane_margin * 0.85;
    if let Some(from) = marked_at {
        bottom = bottom.max(from.y + m.button_height * 0.5 + 24.0);
    }
    let rect = egui::Rect::from_min_max(outer.min, egui::pos2(outer.right(), bottom.min(outer.bottom())));
    painter.set(glass, egui::Shape::Vec(glass_shapes(rect, shown)));
    if let Some(from) = marked_at {
        let to = egui::pos2(rect.left(), from.y);
        let reach = from.x + (to.x - from.x) * shown;
        painter.line_segment(
            [egui::pos2(from.x + 2.0, from.y), egui::pos2(reach, from.y)],
            egui::Stroke::new(1.0, ink(palette::AMBER, 0.7 * shown)),
        );
        painter.rect_filled(
            egui::Rect::from_center_size(to, egui::vec2(6.0, 6.0)),
            0.0,
            ink(palette::AMBER, shown),
        );
    }
    let pass = context.cumulative_pass_nr();
    context.data_mut(|d| d.insert_temp(egui::Id::new("title-pane-last"), (rect, pass)));
    shown < 1.0
}

/// The touch pane's anatomy (board 1b, decision 2), units from the pane's
/// top-left: the title at 16, the body from 50 to 320 (it scrolls beyond),
/// the divider at 328, the footer row from 344 to 400; 24 in at the sides.
mod pane_board {
    pub const SIDE: f32 = 24.0;
    pub const TITLE_TOP: f32 = 16.0;
    pub const BODY_TOP: f32 = 50.0;
    pub const BODY_BOTTOM: f32 = 320.0;
    pub const DIVIDER: f32 = 328.0;
    pub const FOOTER_TOP: f32 = 344.0;
    pub const FOOTER_HEIGHT: f32 = 56.0;
}

/// **The page beside the touch title** (board 1b, decision 2): its glass
/// the pane's whole 616 x 408, the title (22) at its head and no strap, the
/// body between, a divider, and the footer row with the page's BACK at its
/// left and its primary at its right ([`pane_board`]).
fn draw_touch_pane(
    ui: &mut egui::Ui,
    painter: &egui::Painter,
    outer: egui::Rect,
    pane: &mut Pane<'_>,
    marked_at: Option<egui::Pos2>,
    shown: f32,
) {
    use pane_board::*;
    use ui::touch::kit;
    let context = ui.ctx().clone();
    painter.extend(glass_shapes(outer, shown));
    let at = |x: f32, y: f32| outer.min + egui::vec2(x, y);
    let mut page = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(outer)
            .layout(egui::Layout::top_down(egui::Align::Min))
            .id_salt(("title-pane", pane.marked as u8, pane.wide)),
    );
    page.multiply_opacity(shown);
    let heading = kit::text(
        page.painter(),
        pane.heading,
        kit::size::PAGE_TITLE,
        kit::Face::Condensed,
        0.04,
        None,
    );
    page.painter()
        .galley(at(SIDE, TITLE_TOP), heading, colour(palette::TEXT_TITLE));
    let body = egui::Rect::from_min_max(
        at(SIDE, BODY_TOP),
        at(outer.width() - SIDE, BODY_BOTTOM),
    );
    let mut body_ui = page.new_child(
        egui::UiBuilder::new()
            .max_rect(body)
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    if pane.fits {
        (pane.draw)(&mut body_ui, Part::Body);
    } else {
        egui::ScrollArea::vertical()
            .id_salt(("title-pane-body", pane.marked as u8, pane.wide))
            .max_height(body.height())
            .auto_shrink([false, true])
            .show(&mut body_ui, |ui| (pane.draw)(ui, Part::Body));
    }
    page.painter().rect_filled(
        egui::Rect::from_min_size(at(1.0, DIVIDER), egui::vec2(outer.width() - 2.0, 1.0)),
        0.0,
        colour(palette::DIVIDER),
    );
    let footer = egui::Rect::from_min_size(
        at(SIDE, FOOTER_TOP),
        egui::vec2(outer.width() - 2.0 * SIDE, FOOTER_HEIGHT),
    );
    let mut footer_ui = page.new_child(
        egui::UiBuilder::new()
            .max_rect(footer)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    (pane.draw)(&mut footer_ui, Part::Footer);
    context.data_mut(|d| d.remove::<bool>(egui::Id::new(FOCUS_FIRST)));
    if let Some(from) = marked_at {
        let to = egui::pos2(outer.left(), from.y);
        let reach = from.x + (to.x - from.x) * shown;
        painter.line_segment(
            [egui::pos2(from.x + 2.0, from.y), egui::pos2(reach, from.y)],
            egui::Stroke::new(1.0, ink(palette::AMBER, 0.7 * shown)),
        );
    }
    let pass = context.cumulative_pass_nr();
    context.data_mut(|d| d.insert_temp(egui::Id::new("title-pane-last"), (outer, pass)));
}

/// When the open page arrived: this pass if it is new, or a different page
/// from the last pass's.
fn pane_arrival(context: &egui::Context, pane: &Pane<'_>, now: f64) -> f64 {
    let pass = context.cumulative_pass_nr();
    let key = (pane.marked as u8, pane.wide);
    let id = egui::Id::new("title-pane-arrival");
    let arrived = match context.data(|d| d.get_temp::<((u8, bool), u64, f64)>(id)) {
        Some((seen, at_pass, at)) if seen == key && at_pass + 1 >= pass => at,
        _ => {
            if pane.take_focus || context.memory(|m| m.focused().is_some()) {
                context.data_mut(|d| d.insert_temp(egui::Id::new(FOCUS_FIRST), true));
            }
            now
        }
    };
    context.data_mut(|d| d.insert_temp(id, (key, pass, arrived)));
    arrived
}

/// The context flag a newly arrived page sets, which its first control takes
/// (`menu_pages::claim_focus`) to put the focus on itself.
pub(super) const FOCUS_FIRST: &str = "title-pane-focus-first";

/// The glass of a page that has just closed, sliding back and fading; answer
/// whether it is still going.
fn pane_leaving(context: &egui::Context, painter: &egui::Painter, still: bool, now: f64) -> bool {
    let pass = context.cumulative_pass_nr();
    let (last, closing) = (
        egui::Id::new("title-pane-last"),
        egui::Id::new("title-pane-closing"),
    );
    if let Some((rect, seen)) = context.data(|d| d.get_temp::<(egui::Rect, u64)>(last)) {
        context.data_mut(|d| {
            d.remove::<(egui::Rect, u64)>(last);
            if seen + 1 >= pass {
                d.insert_temp(closing, (rect, now));
            }
        });
    }
    let Some((rect, at)) = context.data(|d| d.get_temp::<(egui::Rect, f64)>(closing)) else {
        return false;
    };
    let t = ((now - at) / PANE_CLOSE_SECONDS) as f32;
    if still || t >= 1.0 {
        context.data_mut(|d| d.remove::<(egui::Rect, f64)>(closing));
        return false;
    }
    let gone = ease_out(t.clamp(0.0, 1.0));
    painter.extend(glass_shapes(
        rect.translate(egui::vec2(-PANE_TRAVEL * gone, 0.0)),
        1.0 - gone,
    ));
    true
}

/// A page's glass: darker than a button's, a hairline edge, the rail's amber
/// bar down its left and a short rule across its top.
fn glass_shapes(rect: egui::Rect, shown: f32) -> Vec<egui::Shape> {
    vec![
        egui::Shape::rect_filled(
            rect,
            0.0,
            egui::Color32::from_black_alpha((160.0 * shown) as u8),
        ),
        egui::Shape::rect_stroke(
            rect,
            0.0,
            egui::Stroke::new(1.0, ink(palette::STROKE_CONTROL, shown)),
            egui::StrokeKind::Inside,
        ),
        egui::Shape::rect_filled(
            egui::Rect::from_min_size(rect.min, egui::vec2(3.0, rect.height())),
            0.0,
            ink(palette::AMBER, 0.85 * shown),
        ),
        egui::Shape::rect_filled(
            egui::Rect::from_min_size(rect.min, egui::vec2(rect.width() * 0.3, 2.0)),
            0.0,
            ink(palette::AMBER_DIM, 0.8 * shown),
        ),
    ]
}

/// A hairline across the page.
fn rule(ui: &mut egui::Ui) {
    let (rect, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), 1.0),
        egui::Sense::hover(),
    );
    ui.painter()
        .rect_filled(rect, 0.0, ink(palette::AMBER_DIM, 0.35));
}

/// One button: dark glass, an accent bar on the rail, and its label; `lit`
/// from 0 to 1 lights it, and `flash`, from 0 to 1 while a press plays, runs
/// the press.
fn paint_button(
    painter: &egui::Painter,
    rect: egui::Rect,
    entry: &Entry,
    m: &Measures,
    shown: f32,
    lit: f32,
    flash: Option<f32>,
) {
    if shown <= 0.0 {
        return;
    }
    let lit = ease_out(lit);
    // The press nudges the button right and back.
    let kick = flash.map_or(0.0, |p| (p * std::f32::consts::PI).sin() * 6.0);
    let rect = rect.translate(egui::vec2(kick, 0.0));
    let burst = flash.map_or(0.0, |p| (1.0 - p) * (1.0 - p));

    painter.rect_filled(
        rect,
        0.0,
        egui::Color32::from_black_alpha((110.0 * shown) as u8),
    );
    // The amber sweep from the left edge, reaching further as it lights.
    let sweep = (0.3 + 0.7 * lit) * rect.width();
    gradient(
        painter,
        egui::Rect::from_min_size(rect.min, egui::vec2(sweep, rect.height())),
        ink(palette::AMBER, 0.32 * lit * shown),
        egui::Color32::TRANSPARENT,
    );
    painter.rect_stroke(
        rect,
        0.0,
        egui::Stroke::new(1.0, ink(palette::STROKE_CONTROL, shown)),
        egui::StrokeKind::Inside,
    );
    // The underline, drawn out from the left.
    painter.rect_filled(
        egui::Rect::from_min_size(
            egui::pos2(rect.left(), rect.bottom() - 2.0),
            egui::vec2(rect.width() * lit, 2.0),
        ),
        0.0,
        ink(palette::AMBER, shown),
    );
    // The accent bar, over the rail.
    let bar = if entry.lead {
        palette::AMBER
    } else {
        palette::AMBER_DIM
    };
    painter.rect_filled(
        egui::Rect::from_min_size(rect.min, egui::vec2(3.0 + 5.0 * lit, rect.height())),
        0.0,
        mix(bar, palette::AMBER_BRIGHT, lit, shown),
    );
    // The press: an amber flash over the whole button, and a ring thrown out.
    if let Some(p) = flash {
        painter.rect_filled(rect, 0.0, ink(palette::AMBER, 0.9 * burst * shown));
        painter.rect_stroke(
            rect.expand(3.0 + 16.0 * ease_out(p)),
            0.0,
            egui::Stroke::new(2.0, ink(palette::AMBER_BRIGHT, (1.0 - p) * shown)),
            egui::StrokeKind::Outside,
        );
    }

    let rest = if entry.lead {
        palette::AMBER
    } else {
        palette::TEXT
    };
    let lit_ink = if entry.lead {
        palette::AMBER_BRIGHT
    } else {
        palette::TEXT_TITLE
    };
    let label = mix(rest, lit_ink, lit, shown);
    let label = lerp_colour(label, colour(palette::ON_AMBER), burst);
    // A touch button narrower than the column (OPTIONS, QUIT) centres a
    // smaller label and has no chevron (board 1b).
    let narrow = m.touch && rect.width() < m.column_width - 1.0;
    let size = if narrow {
        ui::touch::kit::size::BUTTON
    } else {
        m.text_size
    };
    let galley = tracked(painter, entry.text, size, 0.10, true);
    let at = if narrow {
        rect.center() - galley.size() * 0.5
    } else {
        egui::pos2(
            rect.left() + m.label_inset + m.label_step * lit,
            rect.center().y - galley.size().y * 0.5,
        )
    };
    painter.galley(at, galley, label);

    // The chevron, arriving at the button's end.
    if lit > 0.0 && !narrow {
        let x = rect.right() - m.chevron_in - 10.0 * (1.0 - lit);
        let (cy, half) = (rect.center().y, 6.0);
        painter.add(egui::Shape::convex_polygon(
            vec![
                egui::pos2(x - half * 0.8, cy - half),
                egui::pos2(x + half * 0.6, cy),
                egui::pos2(x - half * 0.8, cy + half),
            ],
            lerp_colour(
                ink(palette::AMBER, lit * shown),
                colour(palette::ON_AMBER),
                burst,
            ),
            egui::Stroke::NONE,
        ));
    }
}

/// A darkening from the screen's left edge to `reach`, under the column.
fn scrim(painter: &egui::Painter, screen: egui::Rect, reach: f32) {
    gradient(
        painter,
        egui::Rect::from_min_max(screen.min, egui::pos2(reach, screen.max.y)),
        egui::Color32::from_black_alpha(140),
        egui::Color32::TRANSPARENT,
    );
}

/// A rectangle shaded from `left` at its left edge to `right` at its right.
pub(super) fn gradient(painter: &egui::Painter, rect: egui::Rect, left: egui::Color32, right: egui::Color32) {
    if !rect.is_positive() {
        return;
    }
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(rect.left_top(), left);
    mesh.colored_vertex(rect.right_top(), right);
    mesh.colored_vertex(rect.right_bottom(), right);
    mesh.colored_vertex(rect.left_bottom(), left);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    painter.add(egui::Shape::mesh(mesh));
}

/// A condensed line at `size` with `tracking` (em) between letters, in the
/// colour the painter is given.
pub(super) fn tracked(
    painter: &egui::Painter,
    text: &str,
    size: f32,
    tracking: f32,
    condensed: bool,
) -> std::sync::Arc<egui::Galley> {
    let family = if condensed {
        "condensed-700"
    } else {
        "mono-400"
    };
    let job = egui::text::LayoutJob::single_section(
        text.to_owned(),
        egui::TextFormat {
            font_id: egui::FontId::new(size, egui::FontFamily::Name(family.into())),
            extra_letter_spacing: tracking * size,
            color: egui::Color32::PLACEHOLDER,
            ..Default::default()
        },
    );
    painter.layout_job(job)
}

/// A theme colour with its alpha scaled by `alpha`.
pub(super) fn ink(c: theme::Colour, alpha: f32) -> egui::Color32 {
    egui::Color32::from_rgba_unmultiplied(
        c.r,
        c.g,
        c.b,
        (f32::from(c.a) * alpha.clamp(0.0, 1.0)) as u8,
    )
}

/// Two theme colours mixed by `t`, the result's alpha scaled by `alpha`.
pub(super) fn mix(a: theme::Colour, b: theme::Colour, t: f32, alpha: f32) -> egui::Color32 {
    let channel = |x: u8, y: u8| (f32::from(x) + (f32::from(y) - f32::from(x)) * t).round() as u8;
    ink(
        theme::Colour::rgba(
            channel(a.r, b.r),
            channel(a.g, b.g),
            channel(a.b, b.b),
            channel(a.a, b.a),
        ),
        alpha,
    )
}

/// `a` towards `b` by `t`, keeping `a`'s alpha.
pub(super) fn lerp_colour(a: egui::Color32, b: egui::Color32, t: f32) -> egui::Color32 {
    if t <= 0.0 {
        return a;
    }
    let [ar, ag, ab, aa] = a.to_srgba_unmultiplied();
    let [br, bg, bb, _] = b.to_srgba_unmultiplied();
    let channel = |x: u8, y: u8| (f32::from(x) + (f32::from(y) - f32::from(x)) * t).round() as u8;
    egui::Color32::from_rgba_unmultiplied(channel(ar, br), channel(ag, bg), channel(ab, bb), aa)
}

pub(super) fn ease_out(t: f32) -> f32 {
    1.0 - (1.0 - t).powi(3)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pad_bindings::MenuNav;

    /// The title in a host of its own, recording every choice it hands back.
    fn run(host: &mut crate::ui::UiHost, still: bool, chosen: &mut Vec<Choice>) {
        let title = mercs_shell::shell::TitleView {
            has_saves: false,
            career_open: false,
        };
        host.run((1920, 1080), |context| {
            context.data_mut(|d| d.insert_temp(egui::Id::new(STILL), still));
            chosen.extend(draw(context, &title, &None, None));
        });
    }

    /// **A press plays before it acts, and acts once.** The pad focuses the
    /// first button and presses it: nothing is chosen while the flash runs,
    /// then MERCENARY COMMANDER is chosen exactly once, however many frames
    /// follow.
    #[test]
    fn a_press_plays_out_and_then_acts_once() {
        let mut host = crate::ui::UiHost::new();
        let mut chosen = Vec::new();
        run(&mut host, false, &mut chosen);
        for step in [MenuNav::Down, MenuNav::Accept] {
            host.push_pad_step(step);
            run(&mut host, false, &mut chosen);
        }
        assert!(chosen.is_empty(), "not while the press plays: {chosen:?}");
        // A second press during the flash is not a second action.
        host.push_pad_step(MenuNav::Accept);
        run(&mut host, false, &mut chosen);
        std::thread::sleep(std::time::Duration::from_secs_f64(PRESS_SECONDS + 0.05));
        for _ in 0..4 {
            run(&mut host, false, &mut chosen);
        }
        assert_eq!(chosen, [Choice::Commander]);
    }

    /// The title with a page open, in a bare context: `events` per pass, and
    /// the page's body a name field, as the new career's is.
    struct Paged {
        context: egui::Context,
        name: String,
        field: Option<egui::Rect>,
    }

    impl Paged {
        fn new() -> Self {
            let context = egui::Context::default();
            crate::ui::install_theme(&context);
            Self {
                context,
                name: String::new(),
                field: None,
            }
        }

        fn run(&mut self, events: Vec<egui::Event>, page: bool, take_focus: bool) -> Vec<Choice> {
            let title = mercs_shell::shell::TitleView::default();
            let (name, field) = (&mut self.name, &mut self.field);
            let mut chosen = Vec::new();
            let _ = self.context.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1920.0, 1080.0),
                    )),
                    events,
                    ..egui::RawInput::default()
                },
                |context| {
                    context.data_mut(|d| d.insert_temp(egui::Id::new(STILL), true));
                    let mut draw_page = |ui: &mut egui::Ui, part: Part| {
                        if part == Part::Body {
                            *field = Some(super::super::menu_pages::field(ui, "Name", name, "").rect);
                        }
                    };
                    let pane = page.then_some(Pane {
                        marked: Choice::Options,
                        heading: "OPTIONS",
                        strap: "",
                        wide: false,
                        board: false,
                        fits: false,
                        take_focus,
                        draw: &mut draw_page,
                    });
                    chosen.extend(draw(context, &title, &None, pane));
                },
            );
            chosen
        }

        fn key(key: egui::Key) -> Vec<egui::Event> {
            [true, false]
                .map(|pressed| egui::Event::Key {
                    key,
                    physical_key: None,
                    pressed,
                    repeat: false,
                    modifiers: egui::Modifiers::default(),
                })
                .to_vec()
        }

        fn click(at: egui::Pos2) -> [Vec<egui::Event>; 4] {
            let button = |pressed| egui::Event::PointerButton {
                pos: at,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::default(),
            };
            [
                vec![egui::Event::PointerMoved(at)],
                vec![button(true)],
                vec![button(false)],
                Vec::new(),
            ]
        }
    }

    /// **Escape closes a page, but only leaves a field being typed in.** The
    /// new career's page takes the focus to its name field; the first Escape
    /// only leaves the field, and the second closes the page.
    #[test]
    fn escape_leaves_a_field_first_and_then_closes_the_page() {
        let mut paged = Paged::new();
        for _ in 0..2 {
            assert!(paged.run(Vec::new(), true, true).is_empty());
        }
        assert!(
            paged.context.memory(|m| m.focused().is_some()),
            "the arriving page puts the focus in its field"
        );
        paged.run(vec![egui::Event::Text("Kell".into())], true, true);
        assert_eq!(paged.name, "Kell");
        assert!(
            paged.run(Paged::key(egui::Key::Escape), true, true).is_empty(),
            "the first Escape only leaves the field"
        );
        assert_eq!(paged.run(Paged::key(egui::Key::Escape), true, true), [Choice::Close]);
        // With no page, Escape is nobody's.
        assert!(paged.run(Paged::key(egui::Key::Escape), false, false).is_empty());
    }

    /// **A page opened with the pointer lights nothing.** Clicking OPTIONS
    /// chooses it and leaves no focus behind, so the page it opens does not
    /// take the focus and draw its first control lit. And the page takes the
    /// pointer: a click in its field types there.
    #[test]
    fn a_page_opened_by_the_pointer_takes_no_focus_and_takes_clicks() {
        let mut paged = Paged::new();
        paged.run(Vec::new(), false, false);
        let options = paged
            .context
            .read_response(egui::Id::new(("title-button", Choice::Options as u8)))
            .expect("the OPTIONS button")
            .rect
            .center();
        let mut chosen = Vec::new();
        for events in Paged::click(options) {
            chosen.extend(paged.run(events, false, false));
        }
        assert_eq!(chosen, [Choice::Options]);
        assert!(paged.context.memory(|m| m.focused().is_none()));
        for _ in 0..2 {
            paged.run(Vec::new(), true, false);
        }
        assert!(
            paged.context.memory(|m| m.focused().is_none()),
            "the page took the focus from a pointer's press"
        );
        let field = paged.field.expect("the page's field").center();
        for events in Paged::click(field) {
            paged.run(events, true, false);
        }
        paged.run(vec![egui::Event::Text("Kell".into())], true, false);
        assert_eq!(paged.name, "Kell");
    }

    /// **Held still, a press acts in the frame it lands**, which is what the
    /// screen self-test and any driver of the title rely on.
    #[test]
    fn held_still_a_press_acts_at_once() {
        let mut host = crate::ui::UiHost::new();
        let mut chosen = Vec::new();
        run(&mut host, true, &mut chosen);
        for step in [MenuNav::Down, MenuNav::Down, MenuNav::Accept] {
            host.push_pad_step(step);
            run(&mut host, true, &mut chosen);
        }
        assert_eq!(chosen, [Choice::Mercenary], "the second button");
    }

    /// The title on a touch host at `size`, held still; the choices and
    /// every pressable rect of the pass before.
    fn touch_run(
        host: &mut crate::ui::UiHost,
        size: (u32, u32),
        career_open: bool,
    ) -> (Vec<Choice>, Vec<(egui::Id, egui::Rect)>, egui::Rect) {
        let title = mercs_shell::shell::TitleView {
            has_saves: true,
            career_open,
        };
        let mut out = (Vec::new(), Vec::new(), egui::Rect::NOTHING);
        host.run(size, |context| {
            out.1 = ui::touch::kit::pressables(context);
            out.2 = ui::touch::kit::Frame::of(context).nopress();
            context.data_mut(|d| d.insert_temp(egui::Id::new(STILL), true));
            out.0.extend(draw(context, &title, &None, None));
        });
        out
    }

    fn button_rect(host: &crate::ui::UiHost, choice: Choice) -> egui::Rect {
        host.context()
            .read_response(egui::Id::new(("title-button", choice as u8)))
            .expect("the title's button")
            .rect
    }

    /// **The touch title fits** (board 1b; the census: the column cut,
    /// OPTIONS and QUIT off the phone's screen): on the owner's phone, a
    /// 20:9 and a 16:10 tablet, with and without a career open, every
    /// button is inside the no-press edge, 48 high, and OPTIONS and QUIT
    /// share the last row.
    #[test]
    fn the_touch_title_fits_every_display() {
        for (size, density) in ui::touch::kit::DISPLAYS {
            for career_open in [false, true] {
                let mut host = ui::touch::kit::test_host(theme::frame::HEIGHT, density);
                touch_run(&mut host, size, career_open);
                let (_, pressables, nopress) = touch_run(&mut host, size, career_open);
                let count = if career_open { 8 } else { 7 };
                assert_eq!(pressables.len(), count, "{size:?} {career_open}");
                for (_, rect) in &pressables {
                    assert!(nopress.contains_rect(*rect), "{size:?}: {rect:?} outside {nopress:?}");
                    assert!((rect.height() - 48.0).abs() < 0.01, "{rect:?}");
                }
                let (options, quit) = (button_rect(&host, Choice::Options), button_rect(&host, Choice::Quit));
                assert_eq!(options.top(), quit.top());
                assert!((options.width() - 132.0).abs() < 0.01 && (quit.left() - options.right() - 8.0).abs() < 0.01);
                let commander = button_rect(&host, Choice::Commander);
                assert!((commander.width() - 272.0).abs() < 0.01 && (commander.top() - 28.0).abs() < 0.01);
            }
        }
    }

    /// **The pad walks the touch title as the board plans**: the first
    /// step lands on MERCENARY COMMANDER, Down walks the column, Down from
    /// MULTIPLAYER is OPTIONS, Right from it QUIT, Up from QUIT back to
    /// MULTIPLAYER.
    #[test]
    fn the_pad_walks_the_touch_title_in_the_boards_order() {
        let (phone, density) = ui::touch::kit::DISPLAYS[0];
        let mut host = ui::touch::kit::test_host(theme::frame::HEIGHT, density);
        touch_run(&mut host, phone, false);
        let focused = |host: &crate::ui::UiHost| host.context().memory(|m| m.focused());
        let id = |choice: Choice| egui::Id::new(("title-button", choice as u8));
        let step = |host: &mut crate::ui::UiHost, nav: MenuNav| {
            host.push_pad_step(nav);
            touch_run(host, phone, false);
        };
        step(&mut host, MenuNav::Down);
        assert_eq!(focused(&host), Some(id(Choice::Commander)));
        for _ in 0..4 {
            step(&mut host, MenuNav::Down);
        }
        assert_eq!(focused(&host), Some(id(Choice::Multiplayer)));
        step(&mut host, MenuNav::Down);
        assert_eq!(focused(&host), Some(id(Choice::Options)));
        step(&mut host, MenuNav::Right);
        assert_eq!(focused(&host), Some(id(Choice::Quit)));
        step(&mut host, MenuNav::Up);
        assert_eq!(focused(&host), Some(id(Choice::Multiplayer)));
    }

    /// **A finger presses QUIT on the phone** (the census: unreachable).
    #[test]
    fn a_finger_reaches_quit_on_the_phone() {
        let (phone, density) = ui::touch::kit::DISPLAYS[0];
        let mut host = ui::touch::kit::test_host(theme::frame::HEIGHT, density);
        touch_run(&mut host, phone, false);
        let quit = button_rect(&host, Choice::Quit).center();
        let mut chosen = Vec::new();
        for events in Paged::click(quit) {
            host.push_events(events);
            chosen.extend(touch_run(&mut host, phone, false).0);
        }
        assert_eq!(chosen, [Choice::Quit]);
    }

    /// **The desktop title is untouched**: off the fit frame the column
    /// keeps its 380 x 50 buttons, one to a row, and no CLOSE.
    #[test]
    fn the_desktop_title_keeps_its_column() {
        let mut host = crate::ui::UiHost::new();
        host.set_reference_height(theme::frame::HEIGHT);
        let mut chosen = Vec::new();
        run(&mut host, true, &mut chosen);
        let (options, quit) = (button_rect(&host, Choice::Options), button_rect(&host, Choice::Quit));
        assert_eq!((options.width(), options.height()), (COLUMN_WIDTH, BUTTON_HEIGHT));
        assert_eq!(quit.top() - options.top(), BUTTON_HEIGHT + BUTTON_GAP);
        assert_eq!(options.left(), quit.left());
    }
}
