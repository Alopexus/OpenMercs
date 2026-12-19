//! **The server's full-screen console** (ADR 0154): the server's lines on
//! the left, the status on the right, the command line at the bottom.
//!
//! ```text
//!  mercs-server · R2 server · Frozen Plains (FRE2) · 0:12:03 · 3 of 4 pilots
//!  server: Bot2 joined as pilot 1 (slot 1, … │ MATCH
//!  > status                                  │ R2 server
//!  server: R2 server on FRE2, Frozen Plain … │ FRE2  Frozen Plains
//!                                            │ PILOTS  3 of 4 · 0 watchers · 1 ban
//!                                            │ name     mech     tm ping  loss  K score  time
//!                                            │ HEALTH  the last second
//!  ───────────────────────────────────────────────────────────────────────────
//!  > kick Bot2
//!  status · kick <who> · ban <who> · … · Tab completes · PgUp/PgDn · F2 status
//! ```
//!
//! The left pane holds every line the server says ([`crate::log::capture`])
//! and every line typed (`> status`), coloured by [`status::tone`], and
//! scrolls (PgUp, PgDn; Esc back to the newest). The right pane draws the
//! host's [`ServerStatus`]: the match, the pilots and watchers, and the
//! last second's figures, which the log pane no longer carries
//! ([`crate::say_stats!`]). The command line keeps a history (Up, Down)
//! and completes a command's name and the pilot a command names (Tab,
//! Shift+Tab back). Below [`NARROW`] columns the right pane folds away and
//! F2 shows it in the log's place; F2 also hides it on a wide window.
//! Ctrl+L draws everything again.
//!
//! The drawing ([`View`], [`draw`], [`Buffer`]) knows no terminal; the
//! tests draw into a buffer. [`run`] is the terminal's side (crossterm):
//! raw mode on the alternate screen, restored on every way out (a return,
//! an error, a panic on any thread, Ctrl+C).

use std::collections::VecDeque;
use std::io::{self, Write};
use std::sync::Once;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use crate::console;
use crate::host::HostHandle;
use crate::status::{self, Person, ServerStatus, State, Tone};

/// **Below this many columns the status pane folds away** (F2 shows it in
/// the log's place).
pub const NARROW: u16 = 100;
/// The lines the log pane keeps.
pub const LOG_LINES: usize = 5_000;
/// The smallest window drawn; a smaller one is asked to grow.
pub const MIN_WIDTH: u16 = 30;
pub const MIN_HEIGHT: u16 = 8;

// ------------------------------------------------------------ the buffer

/// **How a cell is drawn.**
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Ink {
    #[default]
    Plain,
    /// Rules, the hint row, column heads, a kept slot.
    Dim,
    /// A pane's section heading.
    Heading,
    /// The title bar (reversed).
    Bar,
    /// A said line's tone ([`Tone`]).
    Good,
    Notice,
    Warn,
    Typed,
}

impl From<Tone> for Ink {
    fn from(tone: Tone) -> Self {
        match tone {
            Tone::Plain => Ink::Plain,
            Tone::Good => Ink::Good,
            Tone::Notice => Ink::Notice,
            Tone::Warn => Ink::Warn,
            Tone::Typed => Ink::Typed,
        }
    }
}

/// One character cell.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cell {
    pub ch: char,
    pub ink: Ink,
}

const BLANK: Cell = Cell {
    ch: ' ',
    ink: Ink::Plain,
};

/// **A screen's worth of cells**, and where the cursor stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Buffer {
    pub width: u16,
    pub height: u16,
    cells: Vec<Cell>,
    pub cursor: Option<(u16, u16)>,
}

impl Buffer {
    #[must_use]
    pub fn new(width: u16, height: u16) -> Self {
        Self {
            width,
            height,
            cells: vec![BLANK; usize::from(width) * usize::from(height)],
            cursor: None,
        }
    }

    fn index(&self, x: u16, y: u16) -> usize {
        usize::from(y) * usize::from(self.width) + usize::from(x)
    }

    /// The cell at `x`, `y`.
    #[must_use]
    pub fn cell(&self, x: u16, y: u16) -> Cell {
        self.cells[self.index(x, y)]
    }

    /// **Write `text` from `x`, `y`**, at most `max` cells and not past the
    /// row's end; the cells written.
    pub fn put(&mut self, x: u16, y: u16, text: &str, ink: Ink, max: u16) -> u16 {
        if y >= self.height {
            return 0;
        }
        let room = max.min(self.width.saturating_sub(x));
        let mut n = 0;
        for ch in text.chars() {
            if n >= room {
                break;
            }
            let at = self.index(x + n, y);
            self.cells[at] = Cell {
                ch: if ch.is_control() { ' ' } else { ch },
                ink,
            };
            n += 1;
        }
        n
    }

    /// Fill `width` cells from `x`, `y` with `ch`.
    pub fn fill(&mut self, x: u16, y: u16, width: u16, ch: char, ink: Ink) {
        for i in 0..width.min(self.width.saturating_sub(x)) {
            let at = self.index(x + i, y);
            self.cells[at] = Cell { ch, ink };
        }
    }

    /// Row `y`'s cells.
    #[must_use]
    pub fn row_cells(&self, y: u16) -> &[Cell] {
        let start = self.index(0, y);
        &self.cells[start..start + usize::from(self.width)]
    }

    /// **Row `y` as text**, its trailing blanks dropped.
    #[must_use]
    pub fn row(&self, y: u16) -> String {
        let text: String = self.row_cells(y).iter().map(|c| c.ch).collect();
        text.trim_end().to_owned()
    }

    /// **The whole buffer as text**, a line a row.
    #[must_use]
    pub fn text(&self) -> String {
        (0..self.height)
            .map(|y| self.row(y))
            .collect::<Vec<_>>()
            .join("\n")
    }
}

// --------------------------------------------------------------- the view

/// **A key, as the console reads it** (the terminal's keys mapped in
/// [`run`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    Char(char),
    Enter,
    Backspace,
    Delete,
    Left,
    Right,
    Home,
    End,
    Up,
    Down,
    PageUp,
    PageDown,
    Tab,
    BackTab,
    Esc,
    /// F2: the status pane shown or hidden.
    TogglePane,
    /// Ctrl+L: everything drawn again.
    Redraw,
    /// Ctrl+U: the command line emptied.
    ClearLine,
    /// Ctrl+C.
    Interrupt,
}

/// What a key asks of the console.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    None,
    /// A line entered (Enter), to carry out ([`console::run`]).
    Submit(String),
    Redraw,
    Interrupt,
}

/// Tab's cycle through a word's candidates.
#[derive(Debug, Clone)]
struct Completing {
    /// Where the word starts in the line (characters).
    start: usize,
    candidates: Vec<String>,
    at: usize,
}

/// **The console's state**: the log, its scroll, the command line, the
/// pane's choice and the window's size.
#[derive(Debug, Clone)]
pub struct View {
    log: VecDeque<String>,
    /// Lines pushed in all.
    pushed: usize,
    /// Rows scrolled up from the newest.
    scroll: usize,
    input: Vec<char>,
    cursor: usize,
    history: Vec<String>,
    /// Browsing the history: the entry shown, and the line typed before.
    browsing: Option<(usize, Vec<char>)>,
    completing: Option<Completing>,
    /// A word for the hint row in place of the commands (Tab's candidates).
    hint: Option<String>,
    /// F2's choice on a wide window (the pane shown) and on a narrow one
    /// (the pane in the log's place).
    pane_wide: bool,
    pane_narrow: bool,
    width: u16,
    height: u16,
}

/// Where the body's parts fall.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Layout {
    /// The log pane's columns, `0..log`; zero when the pane takes the body.
    log: u16,
    /// The status pane's first column and width; none when folded.
    pane: Option<(u16, u16)>,
    /// The body's rows, `top..top + rows`.
    top: u16,
    rows: u16,
}

impl View {
    #[must_use]
    pub fn new(width: u16, height: u16) -> Self {
        Self {
            log: VecDeque::new(),
            pushed: 0,
            scroll: 0,
            input: Vec::new(),
            cursor: 0,
            history: Vec::new(),
            browsing: None,
            completing: None,
            hint: None,
            pane_wide: true,
            pane_narrow: false,
            width,
            height,
        }
    }

    /// The window's new size.
    pub fn resize(&mut self, width: u16, height: u16) {
        self.width = width;
        self.height = height;
        self.scroll = self.scroll.min(self.max_scroll());
    }

    /// **A said line, for the log**: kept in view when scrolled up.
    pub fn push(&mut self, line: String) {
        if self.scroll > 0 {
            self.scroll += wrap(&line, self.layout().log).len();
        }
        self.log.push_back(line);
        self.pushed += 1;
        if self.log.len() > LOG_LINES {
            self.log.pop_front();
        }
    }

    /// The command line as typed.
    #[must_use]
    pub fn input(&self) -> String {
        self.input.iter().collect()
    }

    /// Where the command line's cursor stands, in characters.
    #[must_use]
    pub fn cursor(&self) -> usize {
        self.cursor
    }

    /// What the hint row says in place of the commands (Tab's candidates,
    /// the current one in brackets), if anything.
    #[must_use]
    pub fn hint(&self) -> Option<&str> {
        self.hint.as_deref()
    }

    /// Rows scrolled up from the newest.
    #[must_use]
    pub fn scrolled(&self) -> usize {
        self.scroll
    }

    /// The log's last `n` lines.
    #[must_use]
    pub fn tail(&self, n: usize) -> Vec<String> {
        let skip = self.log.len().saturating_sub(n);
        self.log.iter().skip(skip).cloned().collect()
    }

    fn layout(&self) -> Layout {
        let (w, h) = (self.width, self.height);
        let top = 1;
        let rows = h.saturating_sub(4);
        if w >= NARROW {
            if self.pane_wide {
                let pane = (w * 5 / 12).clamp(48, 60);
                let log = w - pane - 1;
                Layout {
                    log,
                    pane: Some((log + 1, pane)),
                    top,
                    rows,
                }
            } else {
                Layout {
                    log: w,
                    pane: None,
                    top,
                    rows,
                }
            }
        } else if self.pane_narrow {
            Layout {
                log: 0,
                pane: Some((0, w)),
                top,
                rows,
            }
        } else {
            Layout {
                log: w,
                pane: None,
                top,
                rows,
            }
        }
    }

    /// The log's rows at the current width, all of them.
    fn total_rows(&self) -> usize {
        let width = self.layout().log;
        self.log.iter().map(|l| wrap(l, width).len()).sum()
    }

    fn max_scroll(&self) -> usize {
        self.total_rows()
            .saturating_sub(usize::from(self.layout().rows))
    }

    /// **A key pressed**, and what it asks.
    pub fn key(&mut self, key: Key, status: &ServerStatus) -> Action {
        if !matches!(key, Key::Tab | Key::BackTab) {
            self.completing = None;
            self.hint = None;
        }
        if !matches!(key, Key::Up | Key::Down) {
            self.browsing = None;
        }
        let page = usize::from(self.layout().rows.saturating_sub(1)).max(1);
        match key {
            Key::Char(c) => {
                self.input.insert(self.cursor, c);
                self.cursor += 1;
            }
            Key::Backspace if self.cursor > 0 => {
                self.cursor -= 1;
                self.input.remove(self.cursor);
            }
            Key::Delete if self.cursor < self.input.len() => {
                self.input.remove(self.cursor);
            }
            Key::Backspace | Key::Delete => {}
            Key::Left => self.cursor = self.cursor.saturating_sub(1),
            Key::Right => self.cursor = (self.cursor + 1).min(self.input.len()),
            Key::Home => self.cursor = 0,
            Key::End => self.cursor = self.input.len(),
            Key::ClearLine => {
                self.input.clear();
                self.cursor = 0;
            }
            Key::Enter => {
                let line = self.input().trim().to_owned();
                self.input.clear();
                self.cursor = 0;
                self.scroll = 0;
                if line.is_empty() {
                    return Action::None;
                }
                if self.history.last() != Some(&line) {
                    self.history.push(line.clone());
                }
                return Action::Submit(line);
            }
            Key::Up => self.history_step(true),
            Key::Down => self.history_step(false),
            Key::PageUp => self.scroll = (self.scroll + page).min(self.max_scroll()),
            Key::PageDown => self.scroll = self.scroll.saturating_sub(page),
            Key::Esc => self.scroll = 0,
            Key::Tab => self.complete(status, true),
            Key::BackTab => self.complete(status, false),
            Key::TogglePane => {
                if self.width >= NARROW {
                    self.pane_wide = !self.pane_wide;
                } else {
                    self.pane_narrow = !self.pane_narrow;
                }
                self.scroll = self.scroll.min(self.max_scroll());
            }
            Key::Redraw => return Action::Redraw,
            Key::Interrupt => return Action::Interrupt,
        }
        Action::None
    }

    fn set_input(&mut self, text: &[char]) {
        self.input = text.to_vec();
        self.cursor = self.input.len();
    }

    fn history_step(&mut self, back: bool) {
        if self.history.is_empty() {
            return;
        }
        let at = match (&self.browsing, back) {
            (None, true) => {
                self.browsing = Some((self.history.len() - 1, self.input.clone()));
                self.history.len() - 1
            }
            (None, false) => return,
            (Some((at, _)), true) => at.saturating_sub(1),
            (Some((at, draft)), false) => {
                if at + 1 >= self.history.len() {
                    let draft = draft.clone();
                    self.browsing = None;
                    self.set_input(&draft);
                    return;
                }
                at + 1
            }
        };
        if let Some((shown, _)) = self.browsing.as_mut() {
            *shown = at;
        }
        let entry: Vec<char> = self.history[at].chars().collect();
        self.set_input(&entry);
    }

    /// **Tab**: the line's last word completed; several candidates are
    /// taken in turn, each Tab the next (Shift+Tab the one before), the
    /// hint row naming them all.
    fn complete(&mut self, status: &ServerStatus, forward: bool) {
        if let Some(c) = self.completing.as_mut() {
            let n = c.candidates.len();
            c.at = if forward {
                (c.at + 1) % n
            } else {
                (c.at + n - 1) % n
            };
            let (start, word) = (c.start, c.candidates[c.at].clone());
            self.replace_word(start, &word);
            self.hint = Some(self.candidates_hint());
            return;
        }
        let line = self.input();
        let (byte, found) = console::candidates(&line, status);
        let start = line[..byte].chars().count();
        match found.len() {
            0 => self.hint = Some("Tab: nothing to complete".to_owned()),
            1 => {
                let mut word = found[0].clone();
                // A command that names someone, ready for the name.
                if start == 0
                    && console::COMMANDS
                        .iter()
                        .any(|(c, takes)| *c == word && !takes.is_empty())
                {
                    word.push(' ');
                }
                self.replace_word(start, &word);
            }
            _ => {
                let at = if forward { 0 } else { found.len() - 1 };
                let word = found[at].clone();
                self.completing = Some(Completing {
                    start,
                    candidates: found,
                    at,
                });
                self.replace_word(start, &word);
                self.hint = Some(self.candidates_hint());
            }
        }
    }

    fn replace_word(&mut self, start: usize, word: &str) {
        let mut text: Vec<char> = self.input[..start.min(self.input.len())].to_vec();
        text.extend(word.chars());
        self.set_input(&text);
    }

    fn candidates_hint(&self) -> String {
        let Some(c) = &self.completing else {
            return String::new();
        };
        let names: Vec<String> = c
            .candidates
            .iter()
            .enumerate()
            .map(|(i, w)| {
                if i == c.at {
                    format!("[{w}]")
                } else {
                    w.clone()
                }
            })
            .collect();
        format!("Tab: {}", names.join("  "))
    }
}

/// **`line` in rows of `width`**: broken at a space where one falls in the
/// row's second half, the rows after the first indented two.
#[must_use]
pub fn wrap(line: &str, width: u16) -> Vec<String> {
    let width = usize::from(width);
    if width < 4 {
        return vec![line.chars().take(width).collect()];
    }
    let chars: Vec<char> = line.chars().collect();
    let mut rows = Vec::new();
    let mut at = 0;
    while at < chars.len() || rows.is_empty() {
        let indent = if rows.is_empty() { 0 } else { 2 };
        let room = width - indent;
        let rest = &chars[at..];
        let take = if rest.len() <= room {
            rest.len()
        } else {
            match rest[..room].iter().rposition(|&c| c == ' ') {
                Some(space) if space >= room / 2 => space + 1,
                _ => room,
            }
        };
        let mut row: String = " ".repeat(indent);
        row.extend(rest[..take].iter());
        rows.push(row.trim_end().to_owned());
        at += take;
        // Spaces where a row broke start no row.
        while at < chars.len() && chars[at] == ' ' && take < rest.len() {
            at += 1;
        }
    }
    rows
}

// --------------------------------------------------------------- drawing

/// **The console drawn** at the view's size.
#[must_use]
pub fn draw(view: &View, status: &ServerStatus) -> Buffer {
    let (w, h) = (view.width, view.height);
    let mut buf = Buffer::new(w, h);
    if w < MIN_WIDTH || h < MIN_HEIGHT {
        buf.put(
            0,
            0,
            &format!("too small ({w}x{h}): a larger window, please"),
            Ink::Warn,
            w,
        );
        return buf;
    }
    let layout = view.layout();
    draw_title(&mut buf, view, status);
    if layout.log > 0 {
        draw_log(&mut buf, view, layout);
    }
    if let Some((x, width)) = layout.pane {
        if x > 0 {
            for y in layout.top..layout.top + layout.rows {
                buf.put(x - 1, y, "│", Ink::Dim, 1);
            }
        }
        draw_pane(&mut buf, status, x, layout.top, width, layout.rows);
    }
    // The rule above the command line, saying what is out of sight.
    let rule = h - 3;
    buf.fill(0, rule, w, '─', Ink::Dim);
    let mut notes = Vec::new();
    if view.scroll > 0 {
        notes.push(format!("{} rows newer below: PgDn, Esc", view.scroll));
    }
    if layout.pane.is_none() {
        notes.push("F2: the status".to_owned());
    } else if layout.log == 0 {
        notes.push("F2: the log".to_owned());
    }
    if !notes.is_empty() {
        let text = format!(" {} ", notes.join(" · "));
        let ink = if view.scroll > 0 {
            Ink::Notice
        } else {
            Ink::Dim
        };
        buf.put(2, rule, &text, ink, w.saturating_sub(2));
    }
    // The command line, its end in sight.
    let line = h - 2;
    buf.put(0, line, "> ", Ink::Typed, w);
    let room = usize::from(w.saturating_sub(3));
    let first = view.cursor.saturating_sub(room);
    let shown: String = view.input.iter().skip(first).take(room + 1).collect();
    buf.put(2, line, &shown, Ink::Plain, w - 2);
    buf.cursor = Some((2 + u16::try_from(view.cursor - first).unwrap_or(0), line));
    // The hint row: the commands, in as many words as the width holds.
    let hint = view.hint.clone().unwrap_or_else(|| {
        let commands = |long: bool| -> Vec<String> {
            console::COMMANDS
                .iter()
                .map(|(c, takes)| {
                    if long && !takes.is_empty() {
                        format!("{c} <who>")
                    } else {
                        (*c).to_owned()
                    }
                })
                .collect()
        };
        let room = usize::from(w - 1);
        let long = format!(
            "{} · Tab completes · PgUp/PgDn · F2 status",
            commands(true).join(" · ")
        );
        if long.chars().count() <= room {
            long
        } else {
            format!("{} · Tab · PgUp/PgDn · F2", commands(false).join(" · "))
        }
    });
    // The bottom right cell is left alone: a terminal may scroll on it.
    buf.put(0, h - 1, &hint, Ink::Dim, w - 1);
    buf
}

fn draw_title(buf: &mut Buffer, view: &View, status: &ServerStatus) {
    let w = view.width;
    buf.fill(0, 0, w, ' ', Ink::Bar);
    let map = if status.map_title.is_empty() {
        status.map.clone()
    } else {
        format!("{} ({})", status.map_title, status.map)
    };
    let mut parts = vec!["mercs-server".to_owned()];
    if !status.name.is_empty() {
        parts.push(status.name.clone());
        parts.push(map);
        parts.push(status::clock(status.match_seconds));
        parts.push(format!(
            "{} of {} pilots{}",
            status.pilots(),
            status.pilot_slots,
            if status.over { " · over" } else { "" }
        ));
    }
    buf.put(1, 0, &parts.join(" · "), Ink::Bar, w.saturating_sub(2));
}

fn draw_log(buf: &mut Buffer, view: &View, layout: Layout) {
    let (width, rows) = (layout.log, usize::from(layout.rows));
    let want = rows + view.scroll;
    // The rows from the newest up, as many as the window and the scroll ask.
    let mut found: Vec<(String, Ink)> = Vec::with_capacity(want);
    for line in view.log.iter().rev() {
        let ink = Ink::from(status::tone(line));
        for row in wrap(line, width).into_iter().rev() {
            found.push((row, ink));
        }
        if found.len() >= want {
            break;
        }
    }
    let skip = view.scroll.min(found.len());
    let shown: Vec<&(String, Ink)> = found.iter().skip(skip).take(rows).collect();
    // The oldest at the top of what is shown, the newest at the bottom.
    let first = layout.top + layout.rows - u16::try_from(shown.len()).unwrap_or(0);
    for (i, (row, ink)) in shown.iter().rev().enumerate() {
        let y = first + u16::try_from(i).unwrap_or(0);
        buf.put(0, y, row, *ink, width);
    }
}

/// The pilots table's columns after the name: mech, team, ping, loss,
/// kills, score, time.
const AFTER_NAME: u16 = 39;

fn pilot_row(p: &Person, name_width: usize) -> String {
    let mut name: String = p.name.chars().take(name_width).collect();
    if p.name.chars().count() > name_width && name_width > 1 {
        name = p.name.chars().take(name_width - 1).collect::<String>() + "…";
    }
    let mech = match (&p.mech, p.pilot) {
        (Some(m), _) => m.chars().take(8).collect(),
        (None, None) => "watcher".to_owned(),
        (None, Some(_)) => "-".to_owned(),
    };
    let team = p.team.map_or_else(|| "-".to_owned(), status::squad);
    let (link, time) = match p.state {
        State::Kept(left) => (format!("kept {left:.0} s"), "-".to_owned()),
        State::Building | State::Playing => (
            format!(
                "{:>4} {:>5}",
                p.ping_ms
                    .map_or_else(|| "-".to_owned(), |ms| ms.to_string()),
                p.loss_percent
                    .map_or_else(|| "-".to_owned(), |l| format!("{l:.1}%"))
            ),
            if p.state == State::Building {
                "load".to_owned()
            } else {
                status::short_clock(p.connected_seconds)
            },
        ),
    };
    let (kills, score) = if p.pilot.is_some() {
        (p.kills.to_string(), p.score.to_string())
    } else {
        ("-".to_owned(), "-".to_owned())
    };
    format!("{name:<name_width$} {mech:<8} {team:>2} {link:>10} {kills:>3} {score:>5} {time:>5}")
}

fn draw_pane(buf: &mut Buffer, status: &ServerStatus, x: u16, top: u16, width: u16, rows: u16) {
    let x = x + 1;
    let inner = width.saturating_sub(2);
    let bottom = top + rows;
    let mut y = top;
    let line = |buf: &mut Buffer, y: &mut u16, text: &str, ink: Ink| {
        if *y < bottom {
            buf.put(x, *y, text, ink, inner);
            *y += 1;
        }
    };
    if status.name.is_empty() {
        line(buf, &mut y, "waiting for the host's first status", Ink::Dim);
        return;
    }
    // The match.
    line(buf, &mut y, "MATCH", Ink::Heading);
    line(buf, &mut y, &status.name, Ink::Plain);
    let map = if status.map_title.is_empty() {
        status.map.clone()
    } else {
        format!("{}  {}", status.map, status.map_title)
    };
    line(buf, &mut y, &map, Ink::Plain);
    line(
        buf,
        &mut y,
        &format!(
            "{} · {}",
            if status.team_game {
                "a team game"
            } else {
                "free for all"
            },
            if status.rules.is_empty() {
                "rules unnamed"
            } else {
                &status.rules
            }
        ),
        Ink::Plain,
    );
    line(
        buf,
        &mut y,
        &format!(
            "clock {}  tick {}{}",
            status::clock(status.match_seconds),
            status.tick,
            if status.over { "  over" } else { "" }
        ),
        Ink::Plain,
    );
    line(
        buf,
        &mut y,
        &format!(
            "running {}  password {}",
            status::clock(status.up_seconds),
            if status.password { "on" } else { "off" }
        ),
        Ink::Plain,
    );
    line(
        buf,
        &mut y,
        &format!(
            "{}  discovery {}",
            status
                .address
                .map_or_else(|| "-".to_owned(), |a| a.to_string()),
            status
                .discovery_port
                .map_or_else(|| "off".to_owned(), |p| p.to_string())
        ),
        Ink::Plain,
    );
    // Where friends join (ADR 0291), once the host has found it: this
    // machine's addresses on every interface, a line each; the loopback's
    // words when it was asked for.
    if let Some(address) = status.address
        && !status.join_at.is_empty()
    {
        if address.ip().is_loopback() {
            line(
                buf,
                &mut y,
                "this machine alone (the loopback)",
                Ink::Notice,
            );
        } else if status.join_at != [address] {
            for (i, at) in status.join_at.iter().take(3).enumerate() {
                let lead = if i == 0 { "join at" } else { "     or" };
                line(buf, &mut y, &format!("{lead} {at}"), Ink::Plain);
            }
        }
    }
    let build: String = status.build.chars().take(16).collect();
    line(
        buf,
        &mut y,
        &format!("protocol {}  build {build}", status.protocol),
        Ink::Plain,
    );
    // The master's listing (ADR 0157), when the server lists itself.
    if status.listing != status::Listing::Off {
        line(
            buf,
            &mut y,
            &status.listing.line(true),
            if matches!(status.listing, status::Listing::Failed { .. }) {
                Ink::Notice
            } else {
                Ink::Plain
            },
        );
    }
    // Whether internet players can reach it (ADR 0160).
    if let Some(reach) = &status.reach {
        line(
            buf,
            &mut y,
            &reach.line(),
            if reach.warns() {
                Ink::Notice
            } else {
                Ink::Plain
            },
        );
        if let Some(check) = reach.check_line() {
            line(buf, &mut y, &check, Ink::Plain);
        }
        // The router's mapping (ADR 0162).
        if let Some(mapping) = reach.mapping_line() {
            line(buf, &mut y, &mapping, Ink::Plain);
        }
    }
    y += 1;
    // The health, held at the pane's foot.
    let s = &status.health;
    let health = [
        ("HEALTH  the last second".to_owned(), Ink::Heading),
        (
            format!(
                "tick mean {:.3} ms  max {:.2} ms",
                s.step_mean_ms, s.step_max_ms
            ),
            Ink::Plain,
        ),
        (
            format!("busy {:.1} %  overruns {}", s.busy_percent, s.overruns),
            if s.overruns > 0 {
                Ink::Notice
            } else {
                Ink::Plain
            },
        ),
        (
            format!(
                "KB/s up {:.1}  down {:.1}",
                s.bytes_up as f64 / 1000.0,
                s.bytes_down as f64 / 1000.0
            ),
            Ink::Plain,
        ),
        (
            format!(
                "view lag max {} ticks  rewound {}",
                s.view_lag_max, s.rewound
            ),
            Ink::Plain,
        ),
    ];
    let health_rows = u16::try_from(health.len()).unwrap_or(0);
    let health_top = bottom.saturating_sub(health_rows).max(y);
    // The pilots between.
    let pilots_end = health_top.saturating_sub(1);
    if y < pilots_end {
        let watchers = status.watchers();
        let mut heading = format!("PILOTS  {} of {}", status.pilots(), status.pilot_slots);
        if watchers > 0 {
            heading.push_str(&format!(" · {watchers} watcher(s)"));
        }
        heading.push_str(&format!(" · {} ban(s)", status.banned.len()));
        if status.waiting > 0 {
            heading.push_str(&format!(" · {} at hello", status.waiting));
        }
        buf.put(x, y, &heading, Ink::Heading, inner);
        y += 1;
    }
    let name_width = usize::from(inner.saturating_sub(AFTER_NAME).clamp(4, 16));
    if y < pilots_end {
        let head = format!(
            "{:<name_width$} {:<8} {:>2} {:>4} {:>5} {:>3} {:>5} {:>5}",
            "name", "mech", "tm", "ping", "loss", "K", "score", "time"
        );
        buf.put(x, y, &head, Ink::Dim, inner);
        y += 1;
    }
    if status.people.is_empty() && y < pilots_end {
        buf.put(x, y, "nobody yet", Ink::Dim, inner);
    }
    let room = usize::from(pilots_end.saturating_sub(y));
    let people = &status.people;
    let (shown, more) = if people.len() > room {
        (
            room.saturating_sub(1),
            people.len() - room.saturating_sub(1),
        )
    } else {
        (people.len(), 0)
    };
    for p in &people[..shown] {
        let ink = match p.state {
            State::Kept(_) => Ink::Dim,
            State::Building => Ink::Notice,
            State::Playing => Ink::Plain,
        };
        buf.put(x, y, &pilot_row(p, name_width), ink, inner);
        y += 1;
    }
    if more > 0 && room > 0 {
        buf.put(
            x,
            y,
            &format!("+{more} more: status lists them"),
            Ink::Dim,
            inner,
        );
    }
    let mut y = health_top;
    for (text, ink) in &health {
        if y < bottom {
            buf.put(x, y, text, *ink, inner);
            y += 1;
        }
    }
}

// ----------------------------------------------------------- the terminal

/// Whether the screen holds the terminal (raw mode, the alternate screen).
static ACTIVE: AtomicBool = AtomicBool::new(false);
static HOOK: Once = Once::new();

/// **Give the terminal back**: the cursor shown, lines wrapped again, the
/// colours reset, the alternate screen left, raw mode off. Once, whichever
/// way out comes first.
pub fn restore() {
    if ACTIVE.swap(false, Ordering::SeqCst) {
        use crossterm::{cursor, execute, style, terminal};
        let _ = execute!(
            io::stdout(),
            style::ResetColor,
            cursor::Show,
            terminal::EnableLineWrap,
            terminal::LeaveAlternateScreen
        );
        let _ = terminal::disable_raw_mode();
    }
}

/// The terminal held for the screen; given back when dropped.
struct Terminal;

impl Terminal {
    fn enter() -> io::Result<Self> {
        use crossterm::{cursor, execute, terminal};
        // A panic on any thread gives the terminal back before it is told.
        HOOK.call_once(|| {
            let before = std::panic::take_hook();
            std::panic::set_hook(Box::new(move |info| {
                restore();
                before(info);
            }));
        });
        terminal::enable_raw_mode()?;
        ACTIVE.store(true, Ordering::SeqCst);
        let held = Self;
        execute!(
            io::stdout(),
            terminal::EnterAlternateScreen,
            terminal::DisableLineWrap,
            cursor::Hide,
            terminal::Clear(terminal::ClearType::All)
        )?;
        Ok(held)
    }
}

impl Drop for Terminal {
    fn drop(&mut self) {
        restore();
    }
}

/// A terminal's key as the console reads it.
fn key_of(event: crossterm::event::KeyEvent) -> Option<Key> {
    use crossterm::event::{KeyCode, KeyEventKind, KeyModifiers};
    if event.kind == KeyEventKind::Release {
        return None;
    }
    // AltGr arrives as Ctrl+Alt: a character still.
    let ctrl = event.modifiers.contains(KeyModifiers::CONTROL)
        && !event.modifiers.contains(KeyModifiers::ALT);
    Some(match event.code {
        KeyCode::Char('c' | 'C') if ctrl => Key::Interrupt,
        KeyCode::Char('l' | 'L') if ctrl => Key::Redraw,
        KeyCode::Char('u' | 'U') if ctrl => Key::ClearLine,
        KeyCode::Char(_) if ctrl => return None,
        KeyCode::Char(c) => Key::Char(c),
        KeyCode::Enter => Key::Enter,
        KeyCode::Backspace => Key::Backspace,
        KeyCode::Delete => Key::Delete,
        KeyCode::Left => Key::Left,
        KeyCode::Right => Key::Right,
        KeyCode::Home => Key::Home,
        KeyCode::End => Key::End,
        KeyCode::Up => Key::Up,
        KeyCode::Down => Key::Down,
        KeyCode::PageUp => Key::PageUp,
        KeyCode::PageDown => Key::PageDown,
        KeyCode::Tab => Key::Tab,
        KeyCode::BackTab => Key::BackTab,
        KeyCode::Esc => Key::Esc,
        KeyCode::F(2) => Key::TogglePane,
        _ => return None,
    })
}

fn set_ink(out: &mut impl Write, ink: Ink) -> io::Result<()> {
    use crossterm::queue;
    use crossterm::style::{Attribute, Color, ResetColor, SetAttribute, SetForegroundColor};
    queue!(out, SetAttribute(Attribute::Reset), ResetColor)?;
    let (colour, attribute) = match ink {
        Ink::Plain => (None, None),
        Ink::Dim => (Some(Color::DarkGrey), None),
        Ink::Heading => (Some(Color::Cyan), Some(Attribute::Bold)),
        Ink::Bar => (None, Some(Attribute::Reverse)),
        Ink::Good => (Some(Color::Green), None),
        Ink::Notice => (Some(Color::Yellow), None),
        Ink::Warn => (Some(Color::Red), Some(Attribute::Bold)),
        Ink::Typed => (Some(Color::White), None),
    };
    if let Some(attribute) = attribute {
        queue!(out, SetAttribute(attribute))?;
    }
    if let Some(colour) = colour {
        queue!(out, SetForegroundColor(colour))?;
    }
    Ok(())
}

/// **Paint `buf`**, the rows that differ from `last` (all without one).
fn paint(out: &mut impl Write, buf: &Buffer, last: Option<&Buffer>) -> io::Result<()> {
    use crossterm::{cursor, queue};
    let same_size = last.is_some_and(|l| l.width == buf.width && l.height == buf.height);
    queue!(out, cursor::Hide)?;
    for y in 0..buf.height {
        if same_size && last.is_some_and(|l| l.row_cells(y) == buf.row_cells(y)) {
            continue;
        }
        queue!(out, cursor::MoveTo(0, y))?;
        let mut ink = None;
        let mut run = String::new();
        let end = if y + 1 == buf.height {
            buf.width.saturating_sub(1)
        } else {
            buf.width
        };
        for x in 0..end {
            let cell = buf.cell(x, y);
            if ink != Some(cell.ink) {
                if !run.is_empty() {
                    queue!(out, crossterm::style::Print(&run))?;
                    run.clear();
                }
                set_ink(out, cell.ink)?;
                ink = Some(cell.ink);
            }
            run.push(cell.ch);
        }
        if !run.is_empty() {
            queue!(out, crossterm::style::Print(&run))?;
        }
    }
    set_ink(out, Ink::Plain)?;
    if let Some((x, y)) = buf.cursor {
        queue!(out, cursor::MoveTo(x, y), cursor::Show)?;
    }
    out.flush()
}

/// **Whether a full screen may be drawn**: standard input and output both
/// a terminal (not a pipe, a file, a service or a test), and on Unix a
/// terminal that is not `dumb`.
#[must_use]
pub fn possible() -> bool {
    use std::io::IsTerminal;
    io::stdin().is_terminal()
        && io::stdout().is_terminal()
        && std::env::var("TERM").as_deref() != Ok("dumb")
}

/// **Run the full-screen console** over `handle` until the host stops; the
/// terminal given back however it ends. Typed lines are carried out as the
/// plain console's are ([`console::run`]) and written to the log file
/// (`console: kick Bot2`). Ctrl+C stops the server at once, as `quit`
/// does; a second Ctrl+C, the host not yet stopped, ends the process.
/// Back on the terminal's own screen it prints the last lines said and
/// typed under the screen (up to 40), so the window keeps how the run
/// ended.
pub fn run(handle: &HostHandle) -> io::Result<()> {
    let (recent, said) = crate::log::capture();
    let mut view = View::new(80, 24);
    for line in recent {
        view.push(line);
    }
    // The lines said before were printed; those after, the screen's alone.
    let opened = view.pushed;
    let result = drive(handle, &mut view, &said);
    restore();
    crate::log::release();
    // What was said after the screen's last look, then the log's tail.
    for line in said.try_iter() {
        view.push(line);
    }
    let fresh = view.pushed - opened;
    for line in view.tail(fresh.min(usize::from(view.height.saturating_sub(2)).clamp(10, 40))) {
        println!("{line}");
    }
    result
}

fn drive(
    handle: &HostHandle,
    view: &mut View,
    said: &std::sync::mpsc::Receiver<String>,
) -> io::Result<()> {
    use crossterm::event::{self, Event};
    use crossterm::{execute, terminal};
    let _terminal = Terminal::enter()?;
    let (w, h) = terminal::size()?;
    view.resize(w, h);
    let mut out = io::BufWriter::with_capacity(1 << 16, io::stdout());
    let mut last: Option<Buffer> = None;
    let mut status = handle.status();
    // When every row was last painted.
    let mut painted_all = Instant::now();
    let mut dirty = true;
    let mut interrupted = false;
    loop {
        if !ACTIVE.load(Ordering::SeqCst) {
            // A panic gave the terminal back.
            return Ok(());
        }
        for line in said.try_iter() {
            view.push(line);
            dirty = true;
        }
        if handle.is_finished() {
            return Ok(());
        }
        let now = handle.status();
        if now != status {
            status = now;
            dirty = true;
        }
        // The window's size asked, not only told: a console whose window
        // changes while its buffer does not (Windows' conhost) sends no
        // resize.
        if let Ok((w, h)) = terminal::size()
            && (w, h) != (view.width, view.height)
        {
            view.resize(w, h);
            last = None;
            execute!(out, terminal::Clear(terminal::ClearType::All))?;
        }
        if painted_all.elapsed() >= Duration::from_secs(1) {
            // Every row again once a second: a line another crate printed
            // is painted over.
            last = None;
        }
        if dirty || last.is_none() {
            let buf = draw(view, &status);
            if last.is_none() {
                painted_all = Instant::now();
            }
            paint(&mut out, &buf, last.as_ref())?;
            last = Some(buf);
            dirty = false;
        }
        if !event::poll(Duration::from_millis(50))? {
            continue;
        }
        match event::read()? {
            Event::Key(k) => {
                let Some(key) = key_of(k) else { continue };
                dirty = true;
                match view.key(key, &status) {
                    Action::None => {}
                    Action::Submit(line) => {
                        crate::log::to_file(&format!("console: {line}"));
                        view.push(format!("> {line}"));
                        let buf = draw(view, &status);
                        paint(&mut out, &buf, last.as_ref())?;
                        last = Some(buf);
                        console::run(handle, &line);
                    }
                    Action::Redraw => {
                        last = None;
                        execute!(out, terminal::Clear(terminal::ClearType::All))?;
                    }
                    Action::Interrupt => {
                        if interrupted {
                            restore();
                            crate::log::release();
                            eprintln!("mercs-server: stopped at once (Ctrl+C twice)");
                            std::process::exit(130);
                        }
                        interrupted = true;
                        crate::log::to_file("console: Ctrl+C");
                        crate::say!("mercs-server: stopping (Ctrl+C)");
                        handle.stop();
                    }
                }
            }
            Event::Resize(w, h) => {
                view.resize(w, h);
                last = None;
                execute!(out, terminal::Clear(terminal::ClearType::All))?;
                dirty = true;
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::host::SecondStats;

    fn pilot(slot: u8, name: &str) -> Person {
        Person {
            slot,
            name: name.to_owned(),
            pilot: Some(usize::from(slot)),
            state: State::Playing,
            key: format!("{slot:08x}"),
            mech: Some("cat00std".to_owned()),
            team: None,
            ping_ms: Some(12 + u32::from(slot)),
            loss_percent: Some(0.4),
            kills: i32::from(slot % 3),
            score: i32::from(slot % 2),
            connected_seconds: 65.0 + f64::from(slot),
        }
    }

    fn status(pilots: usize) -> ServerStatus {
        ServerStatus {
            name: "R2 server".to_owned(),
            map: "FRE2".to_owned(),
            map_title: "Frozen Plains".to_owned(),
            rules: "enhanced".to_owned(),
            tick: 131_040,
            match_seconds: 720.0,
            up_seconds: 750.0,
            password: true,
            address: Some("127.0.0.1:47100".parse().unwrap()),
            discovery_port: Some(47199),
            protocol: 22,
            build: "0e9f8a13".to_owned(),
            pilot_slots: 16,
            watcher_places: 7,
            banned: vec!["Bot3".to_owned()],
            people: (0..pilots)
                .map(|p| pilot(u8::try_from(p).unwrap(), &format!("Bot{}", p + 1)))
                .collect(),
            waiting: 0,
            health: SecondStats {
                ticks: 182,
                step_mean_ms: 0.412,
                step_max_ms: 1.2,
                busy_percent: 7.3,
                bytes_up: 12_400,
                bytes_down: 3_100,
                view_lag_max: 12,
                ..SecondStats::default()
            },
            ..ServerStatus::default()
        }
    }

    fn view(w: u16, h: u16, lines: usize) -> View {
        let mut v = View::new(w, h);
        for i in 0..lines {
            v.push(format!("server: line {i}"));
        }
        v
    }

    fn show(name: &str, buf: &Buffer) {
        println!("--- {name} ({}x{})\n{}", buf.width, buf.height, buf.text());
    }

    #[test]
    fn the_panes_at_120_by_40() {
        let mut v = view(120, 40, 3);
        v.push("server: refused connection 4: banned Bot3".to_owned());
        v.push("> status".to_owned());
        let buf = draw(&v, &status(3));
        show("120x40", &buf);
        assert!(
            buf.row(0)
                .contains("R2 server · Frozen Plains (FRE2) · 0:12:00 · 3 of 16 pilots")
        );
        // The pane: 50 columns wide, after a rule at column 69.
        let (log, pane) = (v.layout().log, v.layout().pane.unwrap());
        assert_eq!((log, pane), (69, (70, 50)));
        assert_eq!(buf.cell(69, 1).ch, '│');
        assert!(buf.row(1).ends_with("│ MATCH"), "{}", buf.row(1));
        assert!(buf.text().contains("127.0.0.1:47100  discovery 47199"));
        assert!(buf.text().contains("PILOTS  3 of 16 · 1 ban(s)"));
        let bot2 = (0..40)
            .map(|y| buf.row(y))
            .find(|r| r.contains("Bot2 "))
            .unwrap();
        assert!(
            bot2.contains("cat00std  -   13  0.4%   1     1  1:06"),
            "{bot2}"
        );
        // The health at the pane's foot, just above the rule.
        assert!(
            buf.row(32).contains("HEALTH  the last second"),
            "{}",
            buf.row(32)
        );
        assert!(buf.row(33).contains("tick mean 0.412 ms  max 1.20 ms"));
        assert!(buf.row(36).contains("view lag max 12 ticks"));
        // The log's newest at the body's foot, coloured by its tone.
        assert!(buf.row(36).starts_with("> status"));
        assert_eq!(buf.cell(0, 35).ink, Ink::Warn);
        assert_eq!(buf.cell(0, 36).ink, Ink::Typed);
        assert_eq!(buf.row(37).chars().next(), Some('─'));
        assert_eq!(buf.row(38), ">");
        assert_eq!(buf.cursor, Some((2, 38)));
        assert!(
            buf.row(39)
                .starts_with("status · kick <who> · ban <who> · unban <who> · bans · end · quit")
        );
    }

    /// **Where friends join** (ADR 0291) under the address: a line an
    /// address on every interface, the loopback's words when bound there.
    #[test]
    fn the_pane_says_where_friends_join() {
        let v = view(120, 40, 3);
        let mut s = status(3);
        s.address = Some("0.0.0.0:47100".parse().unwrap());
        s.join_at = ["192.168.7.32:47100", "25.4.5.6:47100"]
            .map(|a| a.parse().unwrap())
            .to_vec();
        let buf = draw(&v, &s);
        show("every interface", &buf);
        let row = |text: &str| (0..40).find(|&y| buf.row(y).contains(text));
        let address = row("0.0.0.0:47100  discovery 47199").expect("the address");
        assert_eq!(row("join at 192.168.7.32:47100"), Some(address + 1));
        assert_eq!(row("     or 25.4.5.6:47100"), Some(address + 2));
        s.address = Some("127.0.0.1:47100".parse().unwrap());
        s.join_at = vec!["127.0.0.1:47100".parse().unwrap()];
        let buf = draw(&v, &s);
        assert!(buf.text().contains("this machine alone (the loopback)"));
        assert!(!buf.text().contains("join at"));
    }

    #[test]
    fn the_pane_folds_at_80_by_24_and_f2_brings_it() {
        let mut v = view(80, 24, 30);
        let s = status(3);
        let buf = draw(&v, &s);
        show("80x24", &buf);
        assert!(!buf.text().contains("MATCH"));
        assert!(
            buf.row(20).starts_with("server: line 29"),
            "{}",
            buf.row(20)
        );
        assert!(buf.row(21).contains("F2: the status"));
        assert_eq!(
            buf.row(23),
            "status · kick · ban · unban · bans · end · quit · Tab · PgUp/PgDn · F2"
        );
        assert_eq!(v.key(Key::TogglePane, &s), Action::None);
        let buf = draw(&v, &s);
        show("80x24 F2", &buf);
        assert!(buf.row(1).starts_with(" MATCH"), "{}", buf.row(1));
        assert!(!buf.text().contains("server: line"));
        assert!(buf.row(21).contains("F2: the log"));
        // The table at the full width: the names get their 16.
        assert!(buf.text().contains(&format!("{:<16} mech", "name")));
    }

    #[test]
    fn a_long_log_scrolls_and_holds_while_lines_come() {
        let mut v = view(120, 40, 300);
        let s = status(1);
        // 36 rows a page; PgUp moves 35.
        v.key(Key::PageUp, &s);
        v.key(Key::PageUp, &s);
        assert_eq!(v.scrolled(), 70);
        let buf = draw(&v, &s);
        show("scrolled", &buf);
        assert!(
            buf.row(36).starts_with("server: line 229"),
            "{}",
            buf.row(36)
        );
        assert!(buf.row(1).starts_with("server: line 194"), "{}", buf.row(1));
        assert!(buf.row(37).contains("70 rows newer below"));
        // A new line keeps the page where it is.
        v.push("server: Bot4 joined as pilot 3 (slot 3, connection 9)".to_owned());
        let held = draw(&v, &s);
        assert_eq!(held.row(36), buf.row(36));
        assert!(held.row(37).contains("71 rows newer below"));
        // Not past the oldest.
        for _ in 0..20 {
            v.key(Key::PageUp, &s);
        }
        assert_eq!(v.scrolled(), 301 - 36);
        assert!(draw(&v, &s).row(1).starts_with("server: line 0"));
        // Esc back to the newest.
        v.key(Key::Esc, &s);
        assert!(draw(&v, &s).row(36).starts_with("server: Bot4 joined"));
    }

    #[test]
    fn a_table_of_sixteen() {
        let v = view(120, 40, 0);
        let mut s = status(16);
        s.people[5].state = State::Kept(41.0);
        s.people[5].ping_ms = None;
        s.people[6].state = State::Building;
        let buf = draw(&v, &s);
        show("sixteen", &buf);
        for p in 1..=16 {
            assert!(buf.text().contains(&format!("Bot{p} ")), "Bot{p}");
        }
        assert!(buf.text().contains("kept 41 s"));
        assert!(buf.text().contains("load"));
        // A shorter window: what fits, and how many more.
        let v = view(120, 30, 0);
        let buf = draw(&v, &s);
        show("sixteen in 30 rows", &buf);
        assert!(
            buf.text().contains("+8 more: status lists them"),
            "{}",
            buf.text()
        );
        assert!(buf.text().contains("HEALTH"));
    }

    #[test]
    fn a_resize_draws_the_new_size() {
        let mut v = view(120, 40, 5);
        v.push(format!("server: {}", "a long line ".repeat(12)));
        let s = status(2);
        let wide = draw(&v, &s);
        // Three rows of the log's 69 columns.
        assert!(wide.row(34).starts_with("server: a long line"));
        assert!(wide.row(35).starts_with("  a long line"));
        assert!(wide.row(36).starts_with("  line a long line"));
        v.resize(80, 24);
        let narrow = draw(&v, &s);
        show("resized", &narrow);
        assert_eq!((narrow.width, narrow.height), (80, 24));
        // The long line wrapped onto two rows of 80, the pane folded.
        assert!(narrow.row(19).starts_with("server: a long line"));
        assert!(narrow.row(20).starts_with("  "), "{}", narrow.row(20));
        assert!(!narrow.text().contains("MATCH"));
        v.resize(20, 5);
        assert!(draw(&v, &s).row(0).starts_with("too small (20x5)"));
    }

    #[test]
    fn the_command_line_edits_recalls_and_completes() {
        let mut v = View::new(120, 40);
        let s = status(3);
        for c in "statu".chars() {
            v.key(Key::Char(c), &s);
        }
        v.key(Key::Tab, &s);
        assert_eq!(v.input(), "status");
        assert_eq!(v.key(Key::Enter, &s), Action::Submit("status".to_owned()));
        assert_eq!(v.input(), "");
        for c in "kick B".chars() {
            v.key(Key::Char(c), &s);
        }
        v.key(Key::Tab, &s);
        assert_eq!(v.input(), "kick Bot1");
        assert!(draw(&v, &s).row(39).starts_with("Tab: [Bot1]  Bot2  Bot3"));
        v.key(Key::Tab, &s);
        assert_eq!(v.input(), "kick Bot2");
        v.key(Key::BackTab, &s);
        assert_eq!(v.input(), "kick Bot1");
        v.key(Key::Tab, &s);
        assert_eq!(
            v.key(Key::Enter, &s),
            Action::Submit("kick Bot2".to_owned())
        );
        // A verb that names someone, ready for the name.
        v.key(Key::Char('k'), &s);
        v.key(Key::Tab, &s);
        assert_eq!(v.input(), "kick ");
        v.key(Key::ClearLine, &s);
        v.key(Key::Char('z'), &s);
        v.key(Key::Tab, &s);
        assert!(draw(&v, &s).row(39).starts_with("Tab: nothing to complete"));
        // The history, and the line typed before it.
        v.key(Key::Up, &s);
        assert_eq!(v.input(), "kick Bot2");
        v.key(Key::Up, &s);
        assert_eq!(v.input(), "status");
        v.key(Key::Up, &s);
        assert_eq!(v.input(), "status");
        v.key(Key::Down, &s);
        v.key(Key::Down, &s);
        assert_eq!(v.input(), "z");
        // Editing in the middle.
        v.key(Key::Home, &s);
        v.key(Key::Char('a'), &s);
        v.key(Key::End, &s);
        v.key(Key::Backspace, &s);
        assert_eq!(v.input(), "a");
        assert_eq!(draw(&v, &s).cursor, Some((3, 38)));
        assert_eq!(v.key(Key::Interrupt, &s), Action::Interrupt);
        assert_eq!(v.key(Key::Redraw, &s), Action::Redraw);
    }

    #[test]
    fn lines_wrap_at_a_space() {
        assert_eq!(wrap("short", 10), ["short"]);
        assert_eq!(wrap("", 10), [""]);
        assert_eq!(wrap("aaaa bbbb cccc", 10), ["aaaa bbbb", "  cccc"]);
        assert_eq!(wrap("abcdefghijklmnop", 10), ["abcdefghij", "  klmnop"]);
    }

    #[test]
    fn keys_map_from_the_terminal() {
        use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
        let press = |code, m| key_of(KeyEvent::new(code, m));
        assert_eq!(
            press(KeyCode::Char('c'), KeyModifiers::CONTROL),
            Some(Key::Interrupt)
        );
        assert_eq!(
            press(KeyCode::Char('x'), KeyModifiers::NONE),
            Some(Key::Char('x'))
        );
        // AltGr+Q on a German keyboard.
        assert_eq!(
            press(
                KeyCode::Char('@'),
                KeyModifiers::CONTROL | KeyModifiers::ALT
            ),
            Some(Key::Char('@'))
        );
        assert_eq!(
            press(KeyCode::F(2), KeyModifiers::NONE),
            Some(Key::TogglePane)
        );
        let mut up = KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE);
        up.kind = KeyEventKind::Release;
        assert_eq!(key_of(up), None);
    }
}
