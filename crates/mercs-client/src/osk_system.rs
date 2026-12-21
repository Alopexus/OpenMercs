//! **The phone's own keyboard** for the touch shell's text fields (ADR
//! 0316): on Android a finger's tap on a field opens a text entry of the
//! game's activity (`TextEntry.java`), a small window of its own with a
//! real input connection, so the keyboard the player chose types it (swipe
//! typing, corrections, another language), and the field follows it as it
//! is typed. The game's own keyboard ([`crate::osk`]) stays for the pad's A,
//! for a phone whose entry cannot open, and for a player who chooses it
//! (`MERCS_ANDROID_KEYBOARD=own`, the launcher's setting).
//!
//! **The client calls the activity; the activity never calls the client.**
//! The game's process loads the library through NativeActivity, not
//! `System.loadLibrary`, so a Java `native` method there has no binding to
//! count on. What the entry says waits in the activity's inbox and is taken
//! once a shell pass ([`pass`]), by the client's own thread.
//!
//! **A field's text is replaced whole** ([`replacement`]): select all, then
//! the text as a paste (a delete for none), to the focused field as the
//! toolkit's own events, so it does not depend on where the cursor was, a
//! page cannot tell it from typing, and a field's `changed` works as it
//! does for the game's own keys. The field keeps the focus while the entry
//! is up: nothing else can take it (the entry's window takes every touch,
//! and the pad rests while the game's window is not in front), and the pass
//! asks for it again each time.
//!
//! The entry's last key does what the game's own keyboard's does: NEXT
//! moves on to the field that follows and opens the entry on it, DONE and a
//! dismissal (Back, a tap outside, the game going to the background) put it
//! away with the text kept, and SEND sends the line (Enter to the field) and
//! keeps the entry up for the next. A password's text is never logged.

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use crate::osk::{Action, FieldKind, Offered, Out, Variant};

/// **What a field takes**, for the system keyboard's layout and whether it
/// corrects: `TextEntryRules.java` maps each to Android's input type. The
/// numbers ([`Self::code`]) are the Java's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Any text, the keyboard's corrections as it likes.
    Plain,
    /// A name (board 5's capital): its first letter a capital, nothing
    /// rewritten.
    Name,
    /// A list's search: nothing rewritten.
    Search,
    /// Masked, not learnt by the keyboard.
    Password,
    /// A host, or host:port.
    Address,
    /// A stepper's figure.
    Number,
    /// A chat line: sentences, corrected.
    Chat,
}

impl Kind {
    /// The kind of a field of `field`'s typing context, masked if
    /// `secret`, typed as a figure if `numbers` (a stepper's value).
    #[must_use]
    pub fn of(field: &FieldKind, secret: bool, numbers: bool) -> Self {
        if secret {
            return Self::Password;
        }
        if numbers {
            return Self::Number;
        }
        match field.variant {
            Variant::Address => Self::Address,
            Variant::Chat => Self::Chat,
            Variant::Search => Self::Search,
            Variant::Field if field.capital => Self::Name,
            Variant::Field => Self::Plain,
        }
    }

    /// `TextEntryRules.java`'s number for this kind (Android's entry and
    /// the tests read it).
    #[must_use]
    #[cfg_attr(not(target_os = "android"), allow(dead_code))]
    pub const fn code(self) -> i32 {
        match self {
            Self::Plain => 0,
            Self::Name => 1,
            Self::Search => 2,
            Self::Password => 3,
            Self::Address => 4,
            Self::Number => 5,
            Self::Chat => 6,
        }
    }
}

/// `TextEntryRules.java`'s number for a field's last key.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
#[must_use]
pub const fn action_code(action: Action) -> i32 {
    match action {
        Action::Done => 0,
        Action::Next => 1,
        Action::Send => 2,
    }
}

/// **The entry asked for**: its number (the notes it answers with carry
/// it), the label it shows, the field's text, its kind, its last key, and
/// the most characters the field keeps where it has a limit.
#[derive(Clone, PartialEq, Eq)]
pub struct Request {
    pub serial: u32,
    pub label: String,
    pub text: String,
    pub kind: Kind,
    pub action: Action,
    pub limit: Option<usize>,
}

/// Printed without the text: a password's is never logged.
impl std::fmt::Debug for Request {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Request")
            .field("serial", &self.serial)
            .field("label", &self.label)
            .field(
                "text",
                &format_args!("<{} characters>", self.text.chars().count()),
            )
            .field("kind", &self.kind)
            .field("action", &self.action)
            .field("limit", &self.limit)
            .finish()
    }
}

/// **What the entry said**, in order: the whole text as it changed, its
/// last key pressed with the text (NEXT and DONE end it, SEND keeps it),
/// dismissed with the text (Back, a tap outside, the game paused), or that
/// it could not be shown.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
#[derive(Clone, PartialEq, Eq)]
pub enum Said {
    Changed(String),
    Key(Action, String),
    Dismissed(String),
    Failed,
}

/// Printed without the text, as [`Request`].
impl std::fmt::Debug for Said {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let length = |text: &String| format!("<{} characters>", text.chars().count());
        match self {
            Self::Changed(text) => write!(f, "Changed({})", length(text)),
            Self::Key(action, text) => write!(f, "Key({action:?}, {})", length(text)),
            Self::Dismissed(text) => write!(f, "Dismissed({})", length(text)),
            Self::Failed => write!(f, "Failed"),
        }
    }
}

/// One thing the entry numbered `serial` said.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Note {
    pub serial: u32,
    pub said: Said,
}

/// **The activity's inbox read**: `TextEntryRules.Inbox.drain`'s words,
/// three a note (its serial, what it is, the text). Anything else is an
/// error: the entry is then given up and the game's own keys open.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
pub fn notes_from(words: &[String]) -> Result<Vec<Note>, String> {
    if words.len() % 3 != 0 {
        return Err(format!(
            "{} words from the entry, not notes of three",
            words.len()
        ));
    }
    words
        .chunks(3)
        .map(|note| {
            let serial = note[0]
                .parse::<u32>()
                .map_err(|_| "a note without its number".to_owned())?;
            let text = note[2].clone();
            let said = match note[1].as_str() {
                "text" => Said::Changed(text),
                "next" => Said::Key(Action::Next, text),
                "done" => Said::Key(Action::Done, text),
                "send" => Said::Key(Action::Send, text),
                "dismissed" => Said::Dismissed(text),
                "failed" => Said::Failed,
                other => return Err(format!("a note the client does not know: {other}")),
            };
            Ok(Note { serial, said })
        })
        .collect()
}

/// **The system's text entry**: on Android the activity's (`android.rs`'s
/// `SystemEntry`), in a test a stand-in. Every call is the client's, on its
/// own thread.
pub trait Entry: Send {
    /// Show the entry for `request`. An error: it cannot, and the game's
    /// own keys open instead.
    fn open(&mut self, request: &Request) -> Result<(), String>;
    /// What the entries said since the last call, oldest first.
    fn take(&mut self) -> Result<Vec<Note>, String>;
    /// Put the entry numbered `serial` away, if it is still up (its field
    /// went).
    fn close(&mut self, serial: u32);
}

/// An entry kept in the toolkit's memory, for the passes to share.
#[derive(Clone)]
pub struct Shared(Arc<Mutex<dyn Entry>>);

impl Shared {
    #[cfg_attr(not(target_os = "android"), allow(dead_code))]
    pub fn new(entry: impl Entry + 'static) -> Self {
        Self(Arc::new(Mutex::new(entry)))
    }

    fn with<T>(&self, f: impl FnOnce(&mut dyn Entry) -> T) -> T {
        let mut entry = self
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        f(&mut *entry)
    }
}

const BACKEND: &str = "osk-system-entry";
const STATE: &str = "osk-system-state";

/// **Use `entry` for this context's fields**: a test's stand-in (Android's
/// own is found by itself, [`backend`]).
#[cfg(test)]
pub fn install(context: &egui::Context, entry: impl Entry + 'static) {
    let shared = Shared::new(entry);
    context.data_mut(|d| d.insert_temp(egui::Id::new(BACKEND), shared));
}

/// The entry for this context's fields: one installed, else on Android
/// the activity's unless the player chose the game's own keys; elsewhere
/// none.
fn backend(context: &egui::Context) -> Option<Shared> {
    if let Some(shared) = context.data(|d| d.get_temp::<Shared>(egui::Id::new(BACKEND))) {
        return Some(shared);
    }
    #[cfg(target_os = "android")]
    if let Some(shared) = crate::android::system_entry() {
        context.data_mut(|d| d.insert_temp(egui::Id::new(BACKEND), shared.clone()));
        return Some(shared);
    }
    None
}

/// Where the entry on a field is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Phase {
    /// A tap asked for it: opened at this pass's end, when every field has
    /// offered itself.
    Asked,
    /// Up, numbered so.
    Open(u32),
    /// Ended with its text, which reaches the field in the next run: then
    /// the field is let go.
    Ending,
    /// Ended by NEXT, its text reaching the field in the next run: then
    /// on to the next field.
    Next,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct State {
    id: egui::Id,
    numbers: bool,
    phase: Phase,
}

fn state(context: &egui::Context) -> Option<State> {
    context
        .data(|d| d.get_temp::<Option<State>>(egui::Id::new(STATE)))
        .flatten()
}

fn set_state(context: &egui::Context, state: Option<State>) {
    context.data_mut(|d| d.insert_temp(egui::Id::new(STATE), state));
}

/// The entries' numbers, across contexts, so a note never reaches the
/// wrong one.
static SERIAL: AtomicU32 = AtomicU32::new(1);

/// **A finger's tap on the field `id` asks for the phone's keyboard**:
/// whether there is one to ask (Android, not turned off by the player). If
/// so the field takes the focus and the entry opens at this pass's end
/// ([`pass`]); if not, the field is the game's own keys'. `numbers`: a
/// stepper's value, typed as a figure.
pub fn ask(context: &egui::Context, id: egui::Id, numbers: bool) -> bool {
    let Some(backend) = backend(context) else {
        return false;
    };
    if let Some(State {
        phase: Phase::Open(serial),
        ..
    }) = state(context)
    {
        backend.with(|entry| entry.close(serial));
    }
    context.memory_mut(|m| m.request_focus(id));
    set_state(
        context,
        Some(State {
            id,
            numbers,
            phase: Phase::Asked,
        }),
    );
    context.request_repaint();
    true
}

/// **Whether the phone's keyboard has a field**: the game's own keys stay
/// down meanwhile.
#[must_use]
pub fn active(context: &egui::Context) -> bool {
    state(context).is_some()
}

/// What a pass of the phone's keyboard hands back: events for the field in
/// the next run, and a field to open the game's own keys on instead (with
/// whether on the figures) when the entry could not be had.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Passed {
    pub out: Vec<Out>,
    pub fallback: Option<(egui::Id, bool)>,
}

/// The field NEXT goes to from `field`, among those offered.
fn next_of(field: &Offered, offered: &[Offered]) -> Option<egui::Id> {
    crate::osk::kind_of(&field.label)
        .next
        .and_then(|label| offered.iter().find(|o| o.label.eq_ignore_ascii_case(label)))
        .map(|o| o.id)
}

/// The most characters the field labelled `label` keeps, where it says.
fn limit_of(label: &str) -> Option<usize> {
    label
        .eq_ignore_ascii_case(crate::osk::MECH_NAME)
        .then_some(mercs_campaign::career::MECH_NAME_LIMIT)
}

/// The request for the entry on `field`.
fn request_for(field: &Offered, offered: &[Offered], numbers: bool, serial: u32) -> Request {
    let kind = crate::osk::kind_of(&field.label);
    let label = if kind.shown.is_empty() {
        field.label.to_uppercase()
    } else {
        kind.shown.to_owned()
    };
    let action = match kind.action {
        Action::Next if next_of(field, offered).is_none() => Action::Done,
        action => action,
    };
    Request {
        serial,
        label,
        text: field.text.clone(),
        kind: Kind::of(&kind, field.secret, numbers),
        action,
        limit: limit_of(&field.label),
    }
}

/// A text from the entry as the field takes it: no control characters but
/// a line's end, and a figure's comma (a keyboard's decimal mark) a point.
fn clean(text: &str, kind: Kind) -> String {
    let text: String = text
        .chars()
        .filter(|c| *c == '\n' || !c.is_control())
        .collect();
    if kind == Kind::Number {
        text.replace(',', ".")
    } else {
        text
    }
}

/// **The events that replace a focused field's whole text with `text`**:
/// select all, then the text as a paste (a line's ends become spaces in a
/// one-line field, as a paste's do), or a delete when there is none.
#[must_use]
pub fn replacement(text: &str) -> Vec<egui::Event> {
    let key = |key, pressed, modifiers| egui::Event::Key {
        key,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers,
    };
    let mut events = vec![
        key(egui::Key::A, true, egui::Modifiers::COMMAND),
        key(egui::Key::A, false, egui::Modifiers::COMMAND),
    ];
    if text.is_empty() {
        events.push(key(egui::Key::Backspace, true, egui::Modifiers::NONE));
        events.push(key(egui::Key::Backspace, false, egui::Modifiers::NONE));
    } else {
        events.push(egui::Event::Paste(text.to_owned()));
    }
    events
}

/// The one line said when the phone's keyboard cannot be had.
fn fallback_line(label: &str, why: &str) {
    println!(
        "osk: the phone's keyboard did not open on {label} ({why}); the game's own keys instead"
    );
}

/// **The phone's keyboard's pass** (the touch keyboard's first, after the
/// page's, so every field has offered itself): open an entry a tap asked
/// for, take what the entry said and hand it to the field, keep the field
/// focused while it is up, and after its end let the field go or move on
/// to the next. Nothing without an entry ([`ask`]).
pub fn pass(context: &egui::Context, offered: &[Offered]) -> Passed {
    let mut passed = Passed::default();
    let Some(mut state) = state(context) else {
        return passed;
    };
    let Some(backend) = backend(context) else {
        set_state(context, None);
        passed.fallback = Some((state.id, state.numbers));
        return passed;
    };
    let field = |id: egui::Id| offered.iter().find(|o| o.id == id);
    if state.phase == Phase::Next {
        // The text reached the field in the last run: on to the next.
        match field(state.id).and_then(|f| next_of(f, offered)) {
            Some(next) => {
                context.memory_mut(|m| m.request_focus(next));
                state = State {
                    id: next,
                    numbers: false,
                    phase: Phase::Asked,
                };
            }
            None => state.phase = Phase::Ending,
        }
    }
    if state.phase == Phase::Ending {
        // The text reached the field in the last run: it is let go.
        context.memory_mut(|m| m.surrender_focus(state.id));
        set_state(context, None);
        context.request_repaint();
        return passed;
    }
    let Some(here) = field(state.id) else {
        // The page went (or never drew the field): the entry with it.
        if let Phase::Open(serial) = state.phase {
            backend.with(|entry| entry.close(serial));
        }
        set_state(context, None);
        return passed;
    };
    if state.phase == Phase::Asked {
        let request = request_for(
            here,
            offered,
            state.numbers,
            SERIAL.fetch_add(1, Ordering::Relaxed),
        );
        match backend.with(|entry| entry.open(&request)) {
            Ok(()) => {
                println!(
                    "osk: the phone's keyboard on {} ({:?}, {})",
                    request.label,
                    request.kind,
                    request.action.label()
                );
                state.phase = Phase::Open(request.serial);
            }
            Err(why) => {
                fallback_line(&request.label, &why);
                set_state(context, None);
                passed.fallback = Some((state.id, state.numbers));
                return passed;
            }
        }
    }
    let Phase::Open(serial) = state.phase else {
        return passed;
    };
    let kind = Kind::of(
        &crate::osk::kind_of(&here.label),
        here.secret,
        state.numbers,
    );
    let notes = match backend.with(|entry| entry.take()) {
        Ok(notes) => notes,
        Err(why) => {
            backend.with(|entry| entry.close(serial));
            fallback_line(&here.label, &why);
            set_state(context, None);
            passed.fallback = Some((state.id, state.numbers));
            return passed;
        }
    };
    // The text as it last changed; a SEND hands its own line first.
    let mut changed: Option<String> = None;
    for note in notes.into_iter().filter(|note| note.serial == serial) {
        match note.said {
            Said::Changed(text) => changed = Some(text),
            Said::Key(Action::Send, text) => {
                changed = None;
                passed.out.push(Out::Replace(clean(&text, kind)));
                passed.out.push(Out::Key(egui::Key::Enter));
            }
            Said::Key(Action::Next, text) => {
                changed = Some(text);
                state.phase = Phase::Next;
                break;
            }
            Said::Key(Action::Done, text) | Said::Dismissed(text) => {
                changed = Some(text);
                state.phase = Phase::Ending;
                break;
            }
            Said::Failed => {
                fallback_line(&here.label, "the entry could not be shown");
                set_state(context, None);
                passed.out.clear();
                passed.fallback = Some((state.id, state.numbers));
                return passed;
            }
        }
    }
    if let Some(text) = changed {
        passed.out.push(Out::Replace(clean(&text, kind)));
    }
    // The field keeps the focus (a SEND's Enter let it go in the toolkit).
    context.memory_mut(|m| m.request_focus(state.id));
    context.request_repaint();
    set_state(context, Some(state));
    passed
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::osk::{FIELDS, Keyboard, MECH_NAME, is_open, kind_of, offer, offer_with};
    use crate::ui::touch::kit;

    /// The phone's entry, stood in for: what was asked of it, what it is
    /// to say, what it put away.
    #[derive(Default)]
    struct Fake {
        opened: Vec<Request>,
        waiting: Vec<Note>,
        closed: Vec<u32>,
        refuse: bool,
        broken: bool,
    }

    #[derive(Clone, Default)]
    struct Phone(Arc<Mutex<Fake>>);

    impl Entry for Phone {
        fn open(&mut self, request: &Request) -> Result<(), String> {
            let mut fake = self.0.lock().unwrap();
            if fake.refuse {
                return Err("refused by the stand-in".into());
            }
            fake.opened.push(request.clone());
            Ok(())
        }

        fn take(&mut self) -> Result<Vec<Note>, String> {
            let mut fake = self.0.lock().unwrap();
            if fake.broken {
                return Err("broken by the stand-in".into());
            }
            Ok(std::mem::take(&mut fake.waiting))
        }

        fn close(&mut self, serial: u32) {
            self.0.lock().unwrap().closed.push(serial);
        }
    }

    impl Phone {
        /// The entry last opened says `said`.
        fn say(&self, said: Said) {
            let mut fake = self.0.lock().unwrap();
            let serial = fake.opened.last().expect("an entry is open").serial;
            fake.waiting.push(Note { serial, said });
        }

        fn opened(&self) -> Vec<Request> {
            self.0.lock().unwrap().opened.clone()
        }
    }

    /// A page of the shell's: a new career's two names and a chat line
    /// that sends on Enter and empties, as the co-op pages' do; and a
    /// stepper's figure, opened on the figures by `numbers`.
    #[derive(Default)]
    struct Page {
        company: String,
        commander: String,
        say: String,
        figure: String,
        sent: Vec<String>,
        gone: bool,
        numbers: bool,
        ids: std::collections::HashMap<&'static str, egui::Id>,
        rects: std::collections::HashMap<&'static str, egui::Rect>,
    }

    fn pass_with(
        host: &mut crate::ui::UiHost,
        page: &mut Page,
        keys: &mut Keyboard,
        events: Vec<egui::Event>,
        pad: bool,
    ) {
        host.push_events(events);
        let mut out = Vec::new();
        let _ = host.run((2772, 1272), |context| {
            egui::CentralPanel::default().show(context, |ui| {
                ui.add_space(120.0);
                if !page.gone {
                    let company =
                        ui.add(egui::TextEdit::singleline(&mut page.company).id_salt("co"));
                    offer(context, &company, "Company name", &page.company, false);
                    let commander =
                        ui.add(egui::TextEdit::singleline(&mut page.commander).id_salt("cmd"));
                    offer(context, &commander, "Commander", &page.commander, false);
                    page.ids.insert("company", company.id);
                    page.rects.insert("company", company.rect);
                    page.ids.insert("commander", commander.id);
                    page.rects.insert("commander", commander.rect);
                }
                let say = ui.add(egui::TextEdit::singleline(&mut page.say).id_salt("say"));
                let words = page.say.clone();
                offer_with(context, &say, "Say", &words, false, Vec::new());
                if say.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    page.sent.push(std::mem::take(&mut page.say));
                }
                page.ids.insert("say", say.id);
                page.rects.insert("say", say.rect);
                let figure_id = egui::Id::new("figure");
                if std::mem::take(&mut page.numbers) {
                    crate::osk::open_numbers(context, figure_id);
                }
                let figure = ui.add(egui::TextEdit::singleline(&mut page.figure).id(figure_id));
                offer(context, &figure, "Sensitivity", &page.figure, false);
                page.ids.insert("figure", figure.id);
            });
            out = keys.show_touch(context, pad);
        });
        for typed in out {
            match typed {
                Out::Text(text) => host.push_text(&text),
                Out::Key(key) => host.push_key(key),
                Out::Replace(text) => {
                    for event in replacement(&text) {
                        host.push_event(event);
                    }
                }
            }
        }
    }

    fn pass(host: &mut crate::ui::UiHost, page: &mut Page, keys: &mut Keyboard) {
        pass_with(host, page, keys, Vec::new(), false);
    }

    /// A finger down on the field named `name`, then up, then a pass.
    fn tap(host: &mut crate::ui::UiHost, page: &mut Page, keys: &mut Keyboard, name: &str) {
        let at = page.rects[name].center();
        let button = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::default(),
        };
        pass_with(
            host,
            page,
            keys,
            vec![egui::Event::PointerMoved(at), button(true)],
            false,
        );
        pass_with(
            host,
            page,
            keys,
            vec![button(false), egui::Event::PointerGone],
            false,
        );
        pass(host, page, keys);
    }

    /// The entry says `said`; two passes take it and hand it to the field.
    fn hear(
        host: &mut crate::ui::UiHost,
        page: &mut Page,
        keys: &mut Keyboard,
        phone: &Phone,
        said: Said,
    ) {
        phone.say(said);
        pass(host, page, keys);
        pass(host, page, keys);
    }

    fn focused(host: &crate::ui::UiHost) -> Option<egui::Id> {
        host.context().memory(egui::Memory::focused)
    }

    /// A touch shell's page with the phone's keyboard stood in for.
    fn setup() -> (crate::ui::UiHost, Page, Keyboard, Phone) {
        let mut host = kit::test_host(1080.0, 3.0);
        let mut page = Page::default();
        let mut keys = Keyboard::default();
        keys.set_board(true);
        let phone = Phone::default();
        install(host.context(), phone.clone());
        pass(&mut host, &mut page, &mut keys);
        pass(&mut host, &mut page, &mut keys);
        (host, page, keys, phone)
    }

    /// **A finger's tap opens the phone's keyboard, and the field follows
    /// it**: the entry asked for with the field's label, text, kind (a
    /// name) and last key (NEXT: Commander is offered); the game's keys
    /// stay down; each change replaces the field's text whole, wherever its
    /// cursor was.
    #[test]
    fn a_tap_opens_the_phones_keyboard_and_the_field_follows_it() {
        let (mut host, mut page, mut keys, phone) = setup();
        page.company = "Old".into();
        pass(&mut host, &mut page, &mut keys);
        tap(&mut host, &mut page, &mut keys, "company");
        let opened = phone.opened();
        assert_eq!(opened.len(), 1, "one entry asked for: {opened:?}");
        let request = &opened[0];
        assert_eq!(request.label, "COMPANY NAME");
        assert_eq!(request.text, "Old");
        assert_eq!(request.kind, Kind::Name);
        assert_eq!(request.action, Action::Next);
        assert_eq!(request.limit, None);
        assert!(!is_open(host.context()), "the game's keys stay down");
        assert!(active(host.context()));
        assert_eq!(focused(&host), Some(page.ids["company"]));
        hear(
            &mut host,
            &mut page,
            &mut keys,
            &phone,
            Said::Changed("G".into()),
        );
        assert_eq!(page.company, "G");
        // The cursor put at the start: the next change still replaces all.
        let id = page.ids["company"];
        let mut state = egui::TextEdit::load_state(host.context(), id).expect("the field's state");
        state
            .cursor
            .set_char_range(Some(egui::text::CCursorRange::one(
                egui::text::CCursor::new(0),
            )));
        state.store(host.context(), id);
        hear(
            &mut host,
            &mut page,
            &mut keys,
            &phone,
            Said::Changed("Grey Wolf".into()),
        );
        assert_eq!(page.company, "Grey Wolf");
        hear(
            &mut host,
            &mut page,
            &mut keys,
            &phone,
            Said::Changed(String::new()),
        );
        assert_eq!(page.company, "", "an emptied entry empties the field");
        assert_eq!(focused(&host), Some(id), "the field keeps its focus");
        assert!(active(host.context()));
    }

    /// **NEXT moves on**: the text kept, the next field focused and the
    /// entry opened on it (its own label, kind and DONE); DONE then puts it
    /// away, the text kept and the field let go.
    #[test]
    fn next_moves_on_and_done_puts_it_away() {
        let (mut host, mut page, mut keys, phone) = setup();
        tap(&mut host, &mut page, &mut keys, "company");
        hear(
            &mut host,
            &mut page,
            &mut keys,
            &phone,
            Said::Changed("Gre".into()),
        );
        hear(
            &mut host,
            &mut page,
            &mut keys,
            &phone,
            Said::Key(Action::Next, "Grey".into()),
        );
        pass(&mut host, &mut page, &mut keys);
        assert_eq!(page.company, "Grey");
        assert_eq!(
            focused(&host),
            Some(page.ids["commander"]),
            "NEXT moves the focus on"
        );
        let opened = phone.opened();
        assert_eq!(opened.len(), 2, "an entry for the next field: {opened:?}");
        assert_eq!(opened[1].label, "COMMANDER");
        assert_eq!(opened[1].kind, Kind::Name);
        assert_eq!(opened[1].action, Action::Done);
        assert_ne!(opened[1].serial, opened[0].serial);
        hear(
            &mut host,
            &mut page,
            &mut keys,
            &phone,
            Said::Key(Action::Done, "Kel".into()),
        );
        pass(&mut host, &mut page, &mut keys);
        assert_eq!(
            (page.company.as_str(), page.commander.as_str()),
            ("Grey", "Kel")
        );
        assert_eq!(focused(&host), None, "DONE lets the field go");
        assert!(!active(host.context()));
        assert!(!is_open(host.context()));
    }

    /// **SEND sends the line and keeps the entry**: Enter reaches the
    /// field after its text, the page sends and empties it, and the field
    /// is ready for the next line, the entry still up.
    #[test]
    fn send_sends_the_line_and_keeps_the_entry() {
        let (mut host, mut page, mut keys, phone) = setup();
        tap(&mut host, &mut page, &mut keys, "say");
        let request = phone.opened()[0].clone();
        assert_eq!((request.kind, request.action), (Kind::Chat, Action::Send));
        phone.say(Said::Changed("hel".into()));
        phone.say(Said::Key(Action::Send, "hello".into()));
        phone.say(Said::Changed(String::new()));
        pass(&mut host, &mut page, &mut keys);
        pass(&mut host, &mut page, &mut keys);
        pass(&mut host, &mut page, &mut keys);
        assert_eq!(page.sent, ["hello"]);
        assert_eq!(page.say, "");
        assert!(active(host.context()), "the entry stays up");
        assert_eq!(
            focused(&host),
            Some(page.ids["say"]),
            "the field is ready again"
        );
        hear(
            &mut host,
            &mut page,
            &mut keys,
            &phone,
            Said::Key(Action::Send, "again".into()),
        );
        pass(&mut host, &mut page, &mut keys);
        assert_eq!(page.sent, ["hello", "again"]);
    }

    /// **A dismissal keeps the text** (Back, a tap outside, the game
    /// paused): the field holds the entry's last text and is let go.
    #[test]
    fn a_dismissal_keeps_the_text() {
        let (mut host, mut page, mut keys, phone) = setup();
        tap(&mut host, &mut page, &mut keys, "company");
        hear(
            &mut host,
            &mut page,
            &mut keys,
            &phone,
            Said::Changed("Gr".into()),
        );
        hear(
            &mut host,
            &mut page,
            &mut keys,
            &phone,
            Said::Dismissed("Grey".into()),
        );
        pass(&mut host, &mut page, &mut keys);
        assert_eq!(page.company, "Grey");
        assert_eq!(focused(&host), None);
        assert!(!active(host.context()));
        assert!(!is_open(host.context()), "no keys of the game's either");
    }

    /// **The game's own keys when the phone's cannot be had**: an entry
    /// refused, one that says it could not be shown, and an inbox that
    /// cannot be read each open the game's keys on the field, its text kept.
    #[test]
    fn the_games_keys_open_when_the_phones_cannot() {
        let (mut host, mut page, mut keys, phone) = setup();
        phone.0.lock().unwrap().refuse = true;
        tap(&mut host, &mut page, &mut keys, "company");
        assert!(is_open(host.context()), "refused: the game's keys");
        assert!(!active(host.context()));
        assert_eq!(focused(&host), Some(page.ids["company"]));
        host.push_key(egui::Key::Escape);
        pass(&mut host, &mut page, &mut keys);
        assert!(!is_open(host.context()));
        phone.0.lock().unwrap().refuse = false;
        tap(&mut host, &mut page, &mut keys, "commander");
        assert!(active(host.context()));
        hear(
            &mut host,
            &mut page,
            &mut keys,
            &phone,
            Said::Changed("Ke".into()),
        );
        hear(&mut host, &mut page, &mut keys, &phone, Said::Failed);
        assert!(
            is_open(host.context()),
            "could not be shown: the game's keys"
        );
        assert_eq!(focused(&host), Some(page.ids["commander"]));
        assert_eq!(page.commander, "Ke");
        host.push_key(egui::Key::Escape);
        pass(&mut host, &mut page, &mut keys);
        tap(&mut host, &mut page, &mut keys, "company");
        phone.0.lock().unwrap().broken = true;
        pass(&mut host, &mut page, &mut keys);
        assert!(
            is_open(host.context()),
            "an unreadable inbox: the game's keys"
        );
        assert!(!active(host.context()));
        let closed = phone.0.lock().unwrap().closed.clone();
        assert_eq!(
            closed,
            [phone.opened().last().unwrap().serial],
            "and the entry put away"
        );
    }

    /// **The pad's A still opens the game's keys**: a pad cannot type on
    /// the phone's keyboard, so no entry is asked for.
    #[test]
    fn the_pads_a_still_opens_the_games_keys() {
        let (mut host, mut page, mut keys, phone) = setup();
        let company = page.ids["company"];
        host.context().memory_mut(|m| m.request_focus(company));
        pass_with(&mut host, &mut page, &mut keys, Vec::new(), true);
        keys.press_accept();
        pass_with(&mut host, &mut page, &mut keys, Vec::new(), true);
        assert!(is_open(host.context()), "A opens the game's keys");
        assert!(phone.opened().is_empty(), "and asks the phone for nothing");
        assert!(!active(host.context()));
    }

    /// **A field gone puts its entry away** (the page changed under it),
    /// and a note of an entry no longer up touches nothing.
    #[test]
    fn a_field_gone_puts_its_entry_away_and_old_notes_are_ignored() {
        let (mut host, mut page, mut keys, phone) = setup();
        tap(&mut host, &mut page, &mut keys, "company");
        let first = phone.opened()[0].serial;
        page.gone = true;
        pass(&mut host, &mut page, &mut keys);
        assert_eq!(phone.0.lock().unwrap().closed, [first]);
        assert!(!active(host.context()));
        page.gone = false;
        pass(&mut host, &mut page, &mut keys);
        tap(&mut host, &mut page, &mut keys, "commander");
        phone.0.lock().unwrap().waiting.push(Note {
            serial: first,
            said: Said::Key(Action::Done, "stale".into()),
        });
        pass(&mut host, &mut page, &mut keys);
        pass(&mut host, &mut page, &mut keys);
        assert_eq!(page.company, "", "the old entry's note is not this one's");
        assert_eq!(page.commander, "");
        assert!(active(host.context()), "and does not end this one");
    }

    /// **A stepper's figure on the phone**: `open_numbers` asks for a
    /// number entry; a keyboard's decimal comma becomes the point.
    #[test]
    fn a_stepper_types_its_figure_on_the_phone() {
        let (mut host, mut page, mut keys, phone) = setup();
        page.figure = "1.0".into();
        page.numbers = true;
        pass(&mut host, &mut page, &mut keys);
        let opened = phone.opened();
        assert_eq!(opened.len(), 1, "{opened:?}");
        assert_eq!(
            (opened[0].kind, opened[0].text.as_str()),
            (Kind::Number, "1.0")
        );
        assert!(!is_open(host.context()));
        hear(
            &mut host,
            &mut page,
            &mut keys,
            &phone,
            Said::Key(Action::Done, "1,5".into()),
        );
        pass(&mut host, &mut page, &mut keys);
        assert_eq!(page.figure, "1.5");
        assert_eq!(focused(&host), None);
    }

    /// **Nothing changes without the phone's keyboard** (the desktop, the
    /// headset, Android with the game's keys chosen): nothing is asked, and
    /// a tap opens the game's own keys as before.
    #[test]
    fn nothing_changes_without_the_phones_keyboard() {
        let mut host = kit::test_host(1080.0, 3.0);
        let mut page = Page::default();
        let mut keys = Keyboard::default();
        keys.set_board(true);
        assert!(!ask(host.context(), egui::Id::new("any"), false));
        pass(&mut host, &mut page, &mut keys);
        tap(&mut host, &mut page, &mut keys, "company");
        assert!(is_open(host.context()));
        assert!(!active(host.context()));
    }

    /// **Each field's kind and last key** (board 5's table, a password
    /// masked, a stepper's figure), and the numbers `TextEntryRules.java`
    /// shares.
    #[test]
    fn the_kinds_follow_the_fields() {
        let of = |label: &str| Kind::of(&kind_of(label), false, false);
        for (label, kind) in [
            ("Find Mech", Kind::Search),
            ("Company name", Kind::Name),
            ("Commander", Kind::Name),
            ("Slot name", Kind::Plain),
            ("Search personnel", Kind::Search),
            ("Search stock", Kind::Search),
            ("Search equipment", Kind::Search),
            ("Callsign", Kind::Name),
            ("Direct connect", Kind::Address),
            ("Password", Kind::Plain),
            ("Say to the lance", Kind::Chat),
            ("Say", Kind::Chat),
            (MECH_NAME, Kind::Name),
            ("Profile name", Kind::Plain),
            ("Design name", Kind::Plain),
            ("Seed", Kind::Plain),
        ] {
            assert_eq!(of(label), kind, "{label}");
        }
        assert_eq!(FIELDS.len(), 14);
        assert_eq!(Kind::of(&kind_of("Password"), true, false), Kind::Password);
        assert_eq!(
            Kind::of(&kind_of("Lobby password"), true, false),
            Kind::Password
        );
        assert_eq!(Kind::of(&kind_of("Sensitivity"), false, true), Kind::Number);
        let codes = [
            Kind::Plain,
            Kind::Name,
            Kind::Search,
            Kind::Password,
            Kind::Address,
            Kind::Number,
            Kind::Chat,
        ]
        .map(Kind::code);
        assert_eq!(codes, [0, 1, 2, 3, 4, 5, 6]);
        assert_eq!(
            [Action::Done, Action::Next, Action::Send].map(action_code),
            [0, 1, 2]
        );
        assert_eq!(limit_of(MECH_NAME), Some(24));
        assert_eq!(limit_of("Company name"), None);
        let secret = Request {
            serial: 1,
            label: "PASSWORD".into(),
            text: "hunter2".into(),
            kind: Kind::Password,
            action: Action::Done,
            limit: None,
        };
        assert!(
            !format!("{secret:?}").contains("hunter2"),
            "a password is never printed"
        );
        assert!(!format!("{:?}", Said::Changed("hunter2".into())).contains("hunter2"));
    }

    /// **The activity's inbox read**: notes of three words; anything else
    /// refused.
    #[test]
    fn the_inbox_reads_notes_of_three_words() {
        let words = |list: &[&str]| list.iter().map(|w| (*w).to_owned()).collect::<Vec<_>>();
        let notes = notes_from(&words(&[
            "7",
            "text",
            "Gr",
            "7",
            "next",
            "Grey",
            "8",
            "send",
            "hi",
            "8",
            "done",
            "",
            "9",
            "dismissed",
            "x",
            "9",
            "failed",
            "",
        ]))
        .unwrap();
        assert_eq!(
            notes
                .iter()
                .map(|n| (n.serial, n.said.clone()))
                .collect::<Vec<_>>(),
            [
                (7, Said::Changed("Gr".into())),
                (7, Said::Key(Action::Next, "Grey".into())),
                (8, Said::Key(Action::Send, "hi".into())),
                (8, Said::Key(Action::Done, String::new())),
                (9, Said::Dismissed("x".into())),
                (9, Said::Failed),
            ]
        );
        assert!(notes_from(&[]).unwrap().is_empty());
        assert!(notes_from(&words(&["7", "text"])).is_err());
        assert!(notes_from(&words(&["x", "text", ""])).is_err());
        assert!(notes_from(&words(&["7", "shout", ""])).is_err());
    }

    /// **A replacement does not lean on the cursor or the selection**:
    /// a field with its cursor anywhere, or part of it selected, ends with
    /// exactly the new text; an empty one ends empty.
    #[test]
    fn a_replacement_is_the_whole_text() {
        let mut host = kit::test_host(1080.0, 3.0);
        let mut text = "abcdef".to_owned();
        let id = egui::Id::new("field");
        let run = |host: &mut crate::ui::UiHost, text: &mut String, events: Vec<egui::Event>| {
            host.push_events(events);
            let _ = host.run((2772, 1272), |context| {
                egui::CentralPanel::default().show(context, |ui| {
                    ui.add(egui::TextEdit::singleline(text).id(id));
                });
            });
        };
        host.context().memory_mut(|m| m.request_focus(id));
        run(&mut host, &mut text, Vec::new());
        for (from, to, wanted) in [
            (3, 3, "xyz"),
            (1, 4, "Grey Wolf"),
            (0, 0, ""),
            (0, 0, "a\nb"),
        ] {
            let mut state = egui::TextEdit::load_state(host.context(), id).expect("state");
            state
                .cursor
                .set_char_range(Some(egui::text::CCursorRange::two(
                    egui::text::CCursor::new(from),
                    egui::text::CCursor::new(to),
                )));
            state.store(host.context(), id);
            run(&mut host, &mut text, replacement(wanted));
            let expect = if wanted == "a\nb" { "a b" } else { wanted };
            assert_eq!(text, expect, "from a cursor at {from}..{to}");
        }
        assert_eq!(clean("1,5\u{7}", Kind::Number), "1.5");
        assert_eq!(clean("a,b\r", Kind::Plain), "a,b");
    }
}
