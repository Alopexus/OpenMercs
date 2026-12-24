//! Direction B desktop screens. All edits go through the game's validators.
mod addons;
mod finder;
mod settings;
mod setup;
mod support;
mod textures;
mod transfer;
use setup::{Stage, field, secondary};
use transfer::Ask;

use crate::{
    folder_dialog::{self, Chosen},
    machine::{
        Change, Control, Machine, Media, Preset, Reply, Request, ServerStage, ServerState, State,
        Track,
    },
    news,
    runtime::{self, GameLock, Install, Output, Profile, Server},
};
use egui::{Color32 as Color, RichText, Ui, pos2, vec2};
use std::{
    fs::File,
    path::{Path, PathBuf},
    process::Child,
    sync::mpsc::{self, Receiver},
};

const AMBER: Color = Color::from_rgb(242, 178, 51);
const INK: Color = Color::from_rgb(26, 20, 16);
const RAISED: Color = Color::from_rgb(12, 13, 16);
const FIELD: Color = Color::from_rgb(7, 8, 10);
const MUTED: Color = Color::from_rgb(154, 139, 116);
const GOOD: Color = Color::from_rgb(143, 209, 106);
const BAD: Color = Color::from_rgb(255, 75, 58);
const DIM: Color = Color::from_rgb(176, 122, 34);
const BRIGHT: Color = Color::from_rgb(255, 210, 107);
const BODY: Color = Color::from_rgb(201, 192, 176);
const TEXT: Color = Color::from_rgb(237, 230, 216);

/// How two notices begin, so that they are known again.
const STAYS: &str = "The launcher stays open.";
const SERVER_FAULT: &str = "The server window did not close properly";

fn caption(label: &str, size: f32, tracking: f32) -> RichText {
    RichText::new(label)
        .font(egui::FontId::new(
            size,
            egui::FontFamily::Name("condensed-600".into()),
        ))
        .extra_letter_spacing(size * tracking)
}

// Only claim a control during navigation, never while typing, tabbing or repainting.
fn entry_focus(response: &egui::Response) {
    if response.enabled()
        && response
            .ctx
            .data_mut(|d| d.remove_temp::<bool>(egui::Id::new("enter-section")))
            .unwrap_or(false)
    {
        response.request_focus();
        response.scroll_to_me(None);
    }
}

fn focus_ring(ctx: &egui::Context) {
    let Some(response) = ctx
        .memory(|m| m.focused())
        .and_then(|id| ctx.read_response(id))
    else {
        return;
    };
    let rect = response.interact_rect;
    if !rect.is_positive() {
        return;
    }
    let painter = ctx.layer_painter(egui::LayerId::new(
        egui::Order::Foreground,
        egui::Id::new("launcher-focus"),
    ));
    let ring = if rect.left() < 5. {
        rect.shrink(5.)
    } else {
        rect.expand(3.)
    };
    painter.rect_stroke(ring, 6, (2., BRIGHT), egui::StrokeKind::Outside);
}

fn wordmark_uv() -> egui::Rect {
    egui::Rect::from_min_max(
        pos2(48. / 1200., 140. / 400.),
        pos2(1155. / 1200., 231. / 400.),
    )
}

fn gradient(painter: &egui::Painter, rect: egui::Rect, colors: [Color; 4]) {
    let mut mesh = egui::Mesh::default();
    for (point, color) in [
        rect.left_top(),
        rect.right_top(),
        rect.right_bottom(),
        rect.left_bottom(),
    ]
    .into_iter()
    .zip(colors)
    {
        mesh.colored_vertex(point, color);
    }
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    painter.add(mesh);
}

pub(crate) fn middle(value: &str, limit: usize) -> String {
    let len = value.chars().count();
    if len <= limit {
        return value.to_owned();
    }
    let right = limit.saturating_sub(1) / 2;
    let left = limit.saturating_sub(right + 1);
    let start: String = value.chars().take(left).collect();
    let end: String = value.chars().skip(len - right).collect();
    format!("{start}…{end}")
}

#[derive(Clone, Copy, PartialEq)]
enum Failure {
    Graphics,
    Crash,
}

#[derive(PartialEq, Eq, Clone, Copy, Debug, Default)]
enum Page {
    #[default]
    Home,
    Display,
    Sound,
    Rules,
    Controls,
    Files,
    Addons,
    Network,
    Updates,
    Report,
    About,
}
const RAIL: [(Page, &str); 10] = [
    (Page::Display, "DISPLAY"),
    (Page::Sound, "SOUNDTRACK"),
    (Page::Rules, "GAME RULES"),
    (Page::Controls, "CONTROLS"),
    (Page::Files, "GAME FILES"),
    (Page::Addons, "ADDONS"),
    (Page::Network, "MULTIPLAYER"),
    (Page::Updates, "UPDATES"),
    (Page::Report, "REPORT A PROBLEM"),
    (Page::About, "ABOUT"),
];

fn text(label: &str, size: f32) -> RichText {
    RichText::new(label)
        .font(egui::FontId::new(
            size,
            egui::FontFamily::Name("condensed-700".into()),
        ))
        .extra_letter_spacing(
            size * if size == 34. {
                0.03
            } else if size == 17. {
                0.12
            } else {
                0.1
            },
        )
}

fn primary(ui: &mut Ui, label: &str) -> bool {
    ui.add_sized(
        [208., 44.],
        egui::Button::new(text(label, 17.).color(INK)).fill(AMBER),
    )
    .clicked()
}

// Supplement the kit for paths which contain CJK characters. Only load
// installed Windows fonts. No OS typeface belongs in our payload.
#[cfg(windows)]
fn path_font(ctx: &egui::Context) {
    use egui::epaint::text::{FontInsert, FontPriority, InsertFontFamily};
    use egui::{FontData, FontFamily};
    let Some(windows) = crate::machine::paths::env_path("WINDIR") else {
        return;
    };
    if !windows.is_absolute() {
        return;
    }
    let fonts = windows.join("Fonts");
    let choices = [
        "msyh.ttc",
        "msjh.ttc",
        "NotoSansJP-Regular.ttf",
        "msgothic.ttc",
    ];
    if let Some(data) = choices
        .iter()
        .find_map(|file| std::fs::read(fonts.join(file)).ok())
    {
        let families = [
            FontFamily::Monospace,
            FontFamily::Proportional,
            FontFamily::Name("body-400".into()),
            FontFamily::Name("body-500".into()),
            FontFamily::Name("mono-400".into()),
            FontFamily::Name("mono-500".into()),
        ]
        .into_iter()
        .map(|family| InsertFontFamily {
            family,
            priority: FontPriority::Lowest,
        })
        .collect();
        ctx.add_font(FontInsert::new(
            "system-path",
            FontData::from_owned(data),
            families,
        ));
    }
}

fn style(ctx: &egui::Context) {
    #[cfg(windows)]
    path_font(ctx);
    ctx.style_mut(|s| {
        for (kind, font) in &mut s.text_styles {
            font.size = match kind {
                egui::TextStyle::Heading => 34.,
                egui::TextStyle::Monospace => 12.,
                egui::TextStyle::Small => 13.,
                _ => 15.,
            }
        }
        s.spacing.interact_size.y = 34.;
        s.spacing.item_spacing = vec2(10., 8.);
        s.spacing.button_padding = vec2(14., 6.);
        s.visuals.panel_fill = FIELD;
        s.visuals.window_fill = Color::from_rgb(20, 22, 26);
        s.visuals.extreme_bg_color = RAISED;
        s.visuals.selection.bg_fill = Color::from_rgb(71, 50, 16);
        s.visuals.selection.stroke = egui::Stroke::new(1., AMBER);
        let w = &mut s.visuals.widgets;
        for v in [&mut w.inactive, &mut w.hovered, &mut w.active, &mut w.open] {
            v.corner_radius = 4.into();
        }
        for (visual, fill, stroke) in [
            (&mut w.inactive, 15, 51),
            (&mut w.hovered, 31, 102),
            (&mut w.active, 46, 102),
        ] {
            visual.weak_bg_fill = Color::from_white_alpha(fill);
            visual.bg_stroke = egui::Stroke::new(1., Color::from_white_alpha(stroke));
        }
        w.noninteractive.bg_stroke = egui::Stroke::new(1., Color::from_white_alpha(21));
    });
}

fn texture(ctx: &egui::Context, name: &str, bytes: &[u8]) -> egui::TextureHandle {
    let image = image::load_from_memory(bytes)
        .expect("embedded launcher artwork")
        .into_rgba8();
    ctx.load_texture(
        name,
        egui::ColorImage::from_rgba_unmultiplied(
            [image.width() as usize, image.height() as usize],
            &image,
        ),
        egui::TextureOptions::LINEAR,
    )
}

fn background<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> Receiver<T> {
    let (sender, receiver) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = sender.send(work());
    });
    receiver
}

type Job = Receiver<Result<Reply, String>>;
type Update = (&'static str, Receiver<Result<Output, String>>);

#[derive(Default)]
struct Startup {
    presented: bool,
    state: bool,
    acknowledged: bool,
}

impl Startup {
    fn ready(&mut self) -> bool {
        self.presented && self.state && !std::mem::replace(&mut self.acknowledged, true)
    }
}

pub struct Pages {
    pub install: Install,
    pub lease: Option<File>,
    pub owner: Option<isize>,
    pub quit: bool,
    pub restart: bool,
    pub notice: String,
    profile: Option<Profile>,
    machine: Machine,
    page: Page,
    shown: Page,
    tab: String,
    advanced: bool,
    media: Media,
    state: State,
    original: String,
    space: Option<u64>,
    music: String,
    adapters: Vec<String>,
    /// The game, and the dedicated server beside it: at most one of each.
    child: Option<(Child, GameLock)>,
    server: Option<Server>,
    server_password: String,
    logo: egui::TextureHandle,
    art: egui::TextureHandle,
    focus: bool,
    failure: Option<Failure>,
    initial: bool,
    first_run: bool,
    setup: Option<Stage>,
    previous_media: Option<Media>,
    pending_track: Track,
    job: Option<Job>,
    remember: bool,
    finding: bool,
    finder: finder::Finder,
    dialog: Option<(Page, Receiver<Chosen>)>,
    update: Option<Update>,
    transfer: transfer::Transfer,
    status: String,
    offer: Option<runtime::Offer>,
    startup: Startup,
    license: Option<mercs_shell::about::License>,
    modal_opening: bool,
    return_focus: Option<egui::Id>,
    confirmation: Option<&'static str>,
    address: String,
    description: String,
    report: String,
    /// The report's title, until the zip is made and `form` takes it over.
    title: String,
    /// The zip under way is for the form, not for a local export.
    reviewing: bool,
    /// The form was sending when last looked at.
    sending: bool,
    form: Option<mercs_master::report::form::Form>,
    source: String,
    addons: addons::Panel,
    textures: textures::Panel,
    keyboard_mouse: crate::keyboard_mouse::Editor,
    /// The messages on their way, those that came, and the player's say.
    asking: Option<Receiver<Vec<news::Message>>>,
    messages: Vec<news::Message>,
    choice: news::Choice,
}

impl Pages {
    pub fn new(install: Install, ctx: &egui::Context) -> Self {
        style(ctx);
        Self {
            install,
            lease: None,
            owner: None,
            quit: false,
            restart: false,
            notice: String::new(),
            profile: None,
            machine: Machine::default(),
            page: Page::Home,
            shown: Page::Home,
            tab: "DISPLAY".into(),
            advanced: false,
            media: Media::default(),
            state: State::default(),
            original: String::new(),
            space: None,
            music: String::new(),
            adapters: Vec::new(),
            child: None,
            server: None,
            server_password: String::new(),
            logo: texture(
                ctx,
                "wordmark",
                include_bytes!("../../../assets/OpenMercs_Wordmark_1200.png"),
            ),
            art: texture(
                ctx,
                "band",
                include_bytes!("../../../assets/Menu_Background.png"),
            ),
            focus: true,
            failure: None,
            initial: false,
            first_run: false,
            setup: None,
            previous_media: None,
            pending_track: Track::Remade,
            job: None,
            remember: false,
            finding: false,
            finder: Default::default(),
            dialog: None,
            update: None,
            transfer: Default::default(),
            status: "Not checked".into(),
            offer: None,
            startup: Startup::default(),
            license: None,
            modal_opening: false,
            return_focus: None,
            confirmation: None,
            address: String::new(),
            description: String::new(),
            report: String::new(),
            title: String::new(),
            reviewing: false,
            sending: false,
            form: None,
            source: String::new(),
            addons: addons::Panel::default(),
            textures: Default::default(),
            keyboard_mouse: Default::default(),
            asking: None,
            messages: Vec::new(),
            choice: news::Choice::default(),
        }
    }

    pub fn init(&mut self) {
        match Profile::load().and_then(|p| p.lock().map(|lock| (p, lock))) {
            Ok((p, lock)) => {
                self.machine = p.machine.clone();
                self.space = crate::machine::path()
                    .ok()
                    .and_then(|p| runtime::space(p.parent()?));
                self.profile = Some(p);
                self.lease = Some(lock);
                self.choice = news::Choice::load();
                self.initial = true;
                // What a launcher ended in the middle of a packed file left.
                std::thread::spawn(|| {
                    if let Ok(root) = crate::disc::media_root() {
                        crate::packed::sweep(&root);
                    }
                });
                self.first_run = !crate::machine::path().is_ok_and(|p| p.exists());
                if self.first_run {
                    self.setup = Some(Stage::Search);
                }
                self.request(Request::State);
            }
            Err(e) => self.notice = e,
        }
    }

    pub fn on_presented(&mut self) {
        self.startup.presented = true;
        self.finish_startup();
    }

    fn finish_startup(&mut self) {
        if self.lease.is_none() || !self.startup.ready() {
            return;
        }
        if self.install.installed() || news::asked_for() {
            self.ask_for_messages();
        }
        if let Err(e) = self.install.health() {
            self.notice = e;
        } else if self.install.installed() && self.update.is_none() && self.offer.is_none() {
            // A paused or cancelled download stays so until the player says.
            self.updater(if self.machine.check_updates {
                "check at start"
            } else {
                "held"
            });
        }
    }

    /// Look for a message, beside everything else: nothing waits for it.
    fn ask_for_messages(&mut self) {
        if !self.choice.off && self.asking.is_none() {
            self.asking = Some(background(news::fetch));
        }
    }

    /// The game runs. A server alone is not the game.
    pub fn running(&self) -> bool {
        self.child.is_some()
    }
    pub fn capture_binding(&mut self, event: &winit::event::WindowEvent) -> bool {
        self.page == Page::Controls
            && !self.busy()
            && self.lease.is_some()
            && self.keyboard_mouse.event(event)
    }
    pub fn busy(&self) -> bool {
        self.running() || self.working()
    }

    /// The launcher itself is at work.
    fn working(&self) -> bool {
        self.textures.running()
            || self.addons.job.is_some()
            || self.job.is_some()
            || self.finder.working()
            || self
                .update
                .as_ref()
                .is_some_and(|(job, _)| !matches!(*job, "check" | "held" | "cancel"))
    }

    /// Something the launcher stays open for.
    pub fn occupied(&self) -> bool {
        self.busy() || self.server.is_some()
    }

    /// **What a change to the installation, its game files or its ADDONS
    /// waits for** (ADR 0340), as the player is told it.
    fn waits(&self) -> Option<&'static str> {
        match (self.child.is_some(), self.server.is_some()) {
            (true, true) => Some("Close the game and the server window first."),
            (true, false) => Some("Close the game first."),
            (false, true) => Some("Close the server window first."),
            (false, false) => None,
        }
    }

    /// The window's ×: whether the launcher closes. It stays for a game or a
    /// server, and says which.
    pub fn may_close(&mut self) -> bool {
        if let Some(first) = self.waits() {
            self.notice = format!("{STAYS} {first}");
        }
        !self.occupied()
    }

    /// Nothing else is at work, so the settings can be used.
    fn free(&self) -> bool {
        !self.busy() && self.lease.is_some() && self.dialog.is_none()
    }

    /// Nothing runs that a change to the installation would disturb.
    fn still(&self) -> bool {
        self.free() && self.server.is_none()
    }

    fn request(&mut self, request: Request) {
        let install = self.install.clone();
        self.remember = matches!(request, Request::Remember(_));
        self.finding = matches!(request, Request::Find(_) | Request::Remember(_));
        self.job = Some(background(move || install.ask(request)));
    }

    fn updater(&mut self, action: &'static str) {
        let install = self.install.clone();
        if self.update.is_some() || self.textures.running() {
            return;
        }
        if matches!(action, "apply" | "repair" | "rollback")
            && let Some(first) = self.waits()
        {
            self.notice = first.into();
            return;
        }
        self.confirmation = None;
        let by_itself = action == "check at start";
        let action = if by_itself { "check" } else { action };
        let before = std::mem::take(&mut self.status);
        let offer = self.offer.take();
        if action == "apply" && offer.is_none() {
            return;
        }
        self.status = match action {
            "check" => "Checking for updates…".into(),
            "held" => before,
            "cancel" => "Cancelling the download…".into(),
            "apply" => "Verifying and installing the approved update…".into(),
            _ => format!("Working on {action}..."),
        };
        let (progress, orders) = self.transfer.begin(action);
        self.update = Some((
            action,
            background(move || {
                // At the start, after a healthy one: versions before the
                // last are cleared first. The rest does not depend on it.
                if by_itself || action == "held" {
                    let _ = install.tool("mercs-update", &["tidy"]);
                }
                match (action, offer) {
                    ("apply", Some(offer)) => {
                        install.update(&[action, &offer.digest], &progress, orders)
                    }
                    _ if by_itself => install.update(&[action, "--unless-held"], &progress, orders),
                    _ => install.update(&[action], &progress, orders),
                }
            }),
        ));
    }

    fn accept(&mut self, reply: Reply) {
        match reply {
            Reply::Textures(_) => {}
            Reply::Media(media) => {
                self.checked(media);
                self.invalidate_textures();
            }
            Reply::State(state) => {
                self.music = state
                    .originals
                    .as_ref()
                    .map(|p| p.display().to_string())
                    .unwrap_or_default();
                self.state = state;
                self.invalidate_textures();
                self.startup.state = true;
                self.finish_startup();
                if self.initial {
                    self.request(Request::Find(None));
                }
            }
            Reply::Adapters(names) => {
                self.adapters = names;
                self.notice = format!("{} graphics adapters found.", self.adapters.len());
            }
            Reply::Report(zip, ..) if std::mem::take(&mut self.reviewing) => {
                self.review(&zip);
            }
            Reply::Report(zip, files, text) => {
                self.report = format!(
                    "Saved locally in {}\n\nFiles\n{}\n\nDescription\n{}",
                    zip.display(),
                    files.join("\n"),
                    text
                );
            }
        }
    }

    pub fn poll(&mut self) -> bool {
        // Poll the package worker even while first run requests another frame.
        let mut changed = self.poll_textures();
        changed |= self.poll_packages() || self.setup == Some(Stage::Search);
        changed |= self.poll_finder();
        changed |= self.transfer.poll();
        if let Some(asking) = &self.asking {
            match asking.try_recv() {
                Err(mpsc::TryRecvError::Empty) => {}
                answer => {
                    self.asking = None;
                    self.messages = answer.unwrap_or_default();
                    changed |= !self.messages.is_empty();
                }
            }
        }
        // Drawn while it sends, and once more for what came of it.
        let sending = self
            .form
            .as_ref()
            .is_some_and(|form| form.stage() == mercs_master::report::form::Stage::Sending);
        changed |= std::mem::replace(&mut self.sending, sending) || sending;
        if let Some((child, _)) = &mut self.child {
            match child.try_wait() {
                Ok(Some(code)) => {
                    self.child = None;
                    self.keyboard_mouse.reload();
                    self.focus = true;
                    let notice = std::mem::take(&mut self.notice);
                    self.notice = match code.code() {
                        // What befell the server meanwhile is still news.
                        Some(0) if notice.starts_with(SERVER_FAULT) => notice,
                        Some(0) => String::new(),
                        Some(73) => {
                            self.addons = addons::Panel::default();
                            self.page = Page::Addons;
                            "Match the required ADDONS and restart the game.".into()
                        }
                        Some(72) => {
                            self.failure = Some(Failure::Graphics);
                            String::new()
                        }
                        _ => {
                            self.failure = Some(Failure::Crash);
                            String::new()
                        }
                    };
                    self.request(Request::State);
                    changed = true;
                }
                Ok(None) => {}
                Err(e) => self.notice = e.to_string(),
            }
        }
        if let Some(server) = &mut self.server {
            changed |= server.look();
            match server.ended() {
                Ok(Some(status)) => {
                    self.server = None;
                    self.server_password.clear();
                    if !status.success() {
                        self.notice = format!("{SERVER_FAULT} ({status}).");
                    } else if self.notice.starts_with(STAYS) {
                        self.notice.clear();
                    }
                    changed = true;
                }
                Ok(None) => {}
                Err(e) => self.notice = e.to_string(),
            }
        }
        if let Some(job) = &self.job {
            let result = job.try_recv();
            if !matches!(result, Err(mpsc::TryRecvError::Empty)) {
                self.job = None;
                self.finding = false;
                match result.unwrap_or_else(|_| Err("Client settings worker stopped.".into())) {
                    Ok(reply) => self.accept(reply),
                    Err(e) => {
                        self.initial = false;
                        self.reviewing = false;
                        self.focus = true;
                        self.notice = e;
                        if self.setup == Some(Stage::Search) {
                            self.look_around(false);
                        }
                    }
                }
                changed = true;
            }
        }
        if let Some((page, dialog)) = &self.dialog
            && let Ok(answer) = dialog.try_recv()
        {
            self.page = *page;
            self.dialog = None;
            self.focus = true;
            match answer {
                Chosen::Folder(path) => self.dropped(path),
                Chosen::Cancelled => {}
                Chosen::Unavailable(e) => self.notice = e,
            }
            changed = true;
        }
        if let Some((action, job)) = &self.update
            && let Ok(result) = job.try_recv()
        {
            let action = *action;
            self.update = None;
            match &result {
                Ok(output) => self
                    .transfer
                    .end(u8::try_from(output.code).unwrap_or(1), &output.text),
                Err(e) => self.transfer.end(1, e),
            }
            match result {
                Ok(output) if action == "held" && output.code != 11 => {}
                Ok(output) => {
                    self.status = if action == "check" && output.code == 10 {
                        match runtime::Offer::parse(&output.text) {
                            Ok(offer) => {
                                let summary = offer.summary();
                                self.offer = Some(offer);
                                summary
                            }
                            Err(error) => error,
                        }
                    } else {
                        output.text
                    };
                    if self.status.is_empty() {
                        self.status = match output.code {
                            0 => "Complete".into(),
                            10 => "Update available".into(),
                            11 => "The download waits for you".into(),
                            n => format!("Failed ({n})"),
                        }
                    }
                    if matches!(action, "apply" | "rollback" | "repair") && output.code == 0 {
                        self.restart = true;
                        self.quit = true;
                    }
                }
                Err(e) => self.status = e,
            }
            changed = true;
        }
        changed
    }

    pub fn dropped(&mut self, path: PathBuf) {
        // A search or a first look must not lose what he drops meanwhile.
        if self.setup.is_some_and(|stage| stage != Stage::Music)
            && self.dialog.is_none()
            && !self.running()
        {
            self.give(path);
            return;
        }
        if self.busy()
            || self.dialog.is_some()
            || self.confirmation.is_some()
            || self.license.is_some()
        {
            return;
        }
        if self.page != Page::Sound
            && let Some(first) = self.waits()
        {
            self.notice = first.into();
            return;
        }
        match self.page {
            Page::Sound => self.music = path.display().to_string(),
            Page::Addons => {
                self.addons.inspection.clear();
                self.source = path.display().to_string();
            }
            _ => {
                self.choose_folder();
                self.give(path);
            }
        }
    }

    fn browse(&mut self, start: &str) {
        let start = Some(Path::new(start));
        let dialog = folder_dialog::choose(self.owner, "Choose a folder", start);
        self.dialog = Some((self.page, dialog));
    }

    fn play(&mut self, mode: &str) {
        if self.textures.running() || self.running() && mode != "server" {
            return;
        }
        if let Some(path) = crate::machine::paths::env_path("MERCS_PRJ")
            && path != self.media.archive
        {
            self.page = Page::Files;
            self.notice =
                "MERCS_PRJ overrides this selection. Check or clear the override before playing."
                    .into();
            return;
        }
        if !self.media.usable || !self.media.archive.is_file() {
            self.media.usable = false;
            self.choose_folder();
            return;
        }
        let mut args = vec![];
        if matches!(mode, "join" | "checked-join") {
            let address = self.address.trim();
            if address.is_empty()
                || address.starts_with('-')
                || address.contains(char::is_whitespace)
            {
                self.notice = "Enter a host name or address, optionally followed by a port.".into();
                return;
            }
            if mode == "join" && self.check_join() {
                return;
            }
            args.extend(["--connect".into(), self.address.trim().into()]);
        }
        if mode == "my-server" {
            let Some((address, fingerprint)) = self.server.as_ref().and_then(|server| {
                let state = &server.state;
                Some((state.join?, state.fingerprint.clone()))
            }) else {
                return;
            };
            // Its certificate by name: the one certificate is right, and the
            // book of servers is left alone.
            args.extend(["--connect".into(), address.to_string()]);
            args.extend(["--fingerprint".into(), fingerprint]);
            if self.server_asks() {
                if self.server_password.is_empty() {
                    self.page = Page::Network;
                    self.notice = "Type your server’s password, then JOIN MY SERVER.".into();
                    return;
                }
                args.extend(["--net-password".into(), self.server_password.clone()]);
            }
        }
        if mode == "server" {
            if self.server.is_none() {
                match self.install.serve(&self.machine, &self.media.archive) {
                    Ok(server) => {
                        self.server = Some(server);
                        self.notice.clear();
                    }
                    Err(e) => self.notice = e,
                }
            }
            return;
        }
        match self
            .install
            .play(&self.machine, &self.media.archive, mode, &args)
        {
            Ok(child) => {
                self.failure = None;
                self.child = Some(child);
                self.page = Page::Home;
                self.notice.clear();
            }
            Err(e) => self.notice = e,
        }
    }

    fn server_asks(&self) -> bool {
        self.server.as_ref().is_some_and(|s| s.state.password)
    }

    /// **The server this launcher started** (ADR 0340): how it stands, the
    /// way in for a game on this computer, and its window.
    fn server_row(&mut self, ui: &mut Ui) {
        let Some(server) = &self.server else {
            return;
        };
        let ServerState { stage, join, .. } = server.state;
        let words = match (stage, join) {
            (ServerStage::Open, Some(at)) => format!("Server running on port {}.", at.port()),
            (ServerStage::Starting, _) => "Your server is starting.".into(),
            (ServerStage::Ended, _) => "The match on your server has ended.".into(),
            _ => "The server window is open. Press START in it.".into(),
        };
        let open = stage == ServerStage::Open;
        let free = self.free();
        let (mut enter, mut show) = (false, false);
        ui.horizontal_wrapped(|ui| {
            let (dot, _) = ui.allocate_exact_size(vec2(8., 8.), egui::Sense::hover());
            let tone = if open { GOOD } else { BRIGHT };
            ui.painter().circle_filled(dot.center(), 4., tone);
            ui.label(RichText::new(words).size(14.).color(TEXT));
            if open {
                if self.page == Page::Network && self.server_asks() {
                    let password = field(&mut self.server_password, "Password", 140.);
                    ui.add(password.password(true));
                }
                enter = ui
                    .add_enabled(free, secondary("JOIN MY SERVER", 158.))
                    .clicked();
            }
            show = ui.add(secondary("SHOW SERVER WINDOW", 194.)).clicked();
        });
        if enter {
            self.play("my-server");
        } else if show && let Some(Err(e)) = self.server.as_mut().map(Server::show) {
            self.notice = e;
        }
    }

    /// The server on Home, under PLAY, which stays ready.
    fn server_strip(&mut self, ui: &mut Ui, gap: f32) {
        if self.server.is_none() {
            return;
        }
        ui.add_space(gap);
        let strip = egui::Frame::NONE
            .fill(Color::from_white_alpha(10))
            .stroke((1., Color::from_white_alpha(36)))
            .corner_radius(6)
            .inner_margin(egui::Margin::symmetric(14, 8))
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                self.server_row(ui);
            });
        ui.ctx()
            .data_mut(|d| d.insert_temp(egui::Id::new("review-server"), strip.response.rect));
    }

    fn save(&mut self, next: Machine) {
        if let Some(profile) = &mut self.profile {
            match profile.save(next.clone()) {
                Ok(()) => {
                    self.machine = next;
                    self.request(Request::State);
                    self.notice = "Saved. Takes effect at the next start.".into();
                }
                Err(e) => self.notice = e,
            }
        }
    }

    pub fn draw(&mut self, ctx: &egui::Context) {
        if let Some(stage) = self.setup {
            self.setup_page(ctx, stage);
            return;
        }
        let size = ctx.screen_rect().size();
        let small = size.x < 1100.;
        let compact = size.y < 680.;
        let rail = if small { 184. } else { 232. };
        let pad = if small { 32. } else { 48. };
        if ctx.input(|i| i.key_pressed(egui::Key::Escape))
            && !egui::Popup::is_any_open(ctx)
            && self.dialog.is_none()
            && self.confirmation.is_none()
            && self.license.is_none()
        {
            if self.page == Page::Display && self.advanced {
                self.advanced = false;
            } else {
                self.page = Page::Home;
                self.focus = true;
            }
        }
        if self.page != Page::Display {
            self.advanced = false;
        }
        if self.page != Page::Sound {
            self.pending_track = self.machine.soundtrack;
        }
        egui::SidePanel::left("rail")
            .resizable(false)
            .exact_width(rail)
            .frame(egui::Frame::NONE.fill(RAISED))
            .show(ctx, |ui| {
                if self.dialog.is_some() || self.confirmation.is_some() || self.license.is_some() {
                    ui.disable();
                }
                if self.textures.running() {
                    ui.disable();
                }
                self.rail(ui, rail, small || compact);
            });
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(FIELD))
            .show(ctx, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt(format!("{:?}", self.page))
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let page = self.page;
                        ctx.data_mut(|d| {
                            d.insert_temp(
                                egui::Id::new("enter-section"),
                                self.shown != page && page != Page::Home,
                            )
                        });
                        self.shown = page;
                        if page == Page::Home {
                            ui.spacing_mut().item_spacing.y = 0.;
                            self.band(ui, compact, pad);
                        }
                        egui::Frame::NONE
                            .inner_margin(egui::Margin::symmetric(
                                pad as i8,
                                if page == Page::Home {
                                    0
                                } else if compact {
                                    28
                                } else {
                                    40
                                },
                            ))
                            .show(ui, |ui| {
                                if page != Page::Home {
                                    ui.set_max_width(ui.available_width().min(820.));
                                    let title = if page == Page::Display && self.advanced {
                                        if ui
                                            .add(
                                                egui::Label::new(
                                                    caption("‹ DISPLAY", 13., 0.1).color(AMBER),
                                                )
                                                .sense(egui::Sense::click()),
                                            )
                                            .clicked()
                                        {
                                            self.advanced = false;
                                        }
                                        "ALL GRAPHICS OPTIONS"
                                    } else {
                                        RAIL.iter().find(|(p, _)| *p == page).unwrap().1
                                    };
                                    if page != Page::About {
                                        ui.heading(
                                            text(title, 34.)
                                                .line_height(Some(36.))
                                                .color(Color::WHITE),
                                        );
                                        ui.add_space(6.);
                                    }
                                }
                                let gap = if small { 16. } else { 24. };
                                if page == Page::Home {
                                    self.server_strip(ui, gap);
                                    self.update_strip(ui, gap);
                                    self.texture_row(ui);
                                }
                                self.banner(ui, page, gap);
                                if page == Page::Home {
                                    self.message(ui, gap);
                                    ui.add_space(if small { 16. } else { 28. });
                                }
                                let waiting = match page {
                                    Page::Files => "Other game files wait.",
                                    Page::Addons => "Changes to ADDONS wait.",
                                    Page::Updates => "Updates wait.",
                                    _ => "",
                                };
                                if let Some(first) = self.waits().filter(|_| !waiting.is_empty()) {
                                    ui.colored_label(AMBER, format!("{waiting} {first}"));
                                }
                                // Updates keeps its strip in use while the game
                                // runs, and Multiplayer the server's card. They
                                // rest the remainder themselves.
                                let usable = match page {
                                    Page::Updates | Page::Network => true,
                                    Page::Addons => self.still(),
                                    _ => self.free(),
                                };
                                ui.add_enabled_ui(usable, |ui| match page {
                                    Page::Home => self.summary(ui, small),
                                    Page::Files => self.files(ui),
                                    Page::Display => self.display(ui),
                                    Page::Sound => self.sound(ui),
                                    Page::Rules => self.rules(ui),
                                    Page::Controls => self.controls(ui),
                                    Page::Network => self.network(ui),
                                    Page::Updates => self.updates(ui),
                                    Page::Report => self.reports(ui),
                                    Page::Addons => self.addons(ui),
                                    Page::About => self.about(ui),
                                });
                            });
                    });
            });
        ctx.data_mut(|d| d.remove::<bool>(egui::Id::new("enter-section")));
        self.modal(ctx);
        self.help(ctx);
        focus_ring(ctx);
    }

    fn rail(&mut self, ui: &mut Ui, width: f32, compact: bool) {
        ui.spacing_mut().item_spacing.y = 0.;
        // Extend the Home target above and below the ink, leaving room for focus.
        ui.add_space(16.);
        let logo_width = width - 48.;
        let (rect, home) = ui.allocate_exact_size(
            // Omit the transparent margins of the 1200 × 400 project wordmark.
            vec2(width, logo_width * 91. / 1107. + 24.),
            egui::Sense::click(),
        );
        #[cfg(test)]
        ui.ctx()
            .data_mut(|d| d.insert_temp(egui::Id::new("review-home"), home.id));
        const HOVER: u8 = 20;
        home.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::Button, home.enabled(), "Home")
        });
        if home.hovered() {
            ui.painter()
                .rect_filled(rect, 0, Color::from_white_alpha(HOVER));
        }
        ui.painter().image(
            self.logo.id(),
            rect.shrink2(vec2(24., 12.)),
            wordmark_uv(),
            Color::WHITE,
        );
        if home
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text("Home  ·  Esc")
            .clicked()
        {
            self.page = Page::Home;
            self.confirmation = None;
            self.focus = true;
        }
        ui.add_space(if compact { 12. } else { 20. });
        for (page, label) in RAIL {
            if page == Page::Network {
                ui.add_space(8.);
                let (rect, _) = ui.allocate_exact_size(vec2(width, 1.), egui::Sense::hover());
                ui.painter().rect_filled(
                    rect.shrink2(vec2(24., 0.)),
                    0,
                    Color::from_white_alpha(20),
                );
                ui.add_space(8.);
            }
            let current = self.page == page;
            let (rect, response) = ui.allocate_exact_size(
                vec2(width, if compact { 34. } else { 40. }),
                egui::Sense::click(),
            );
            let p = ui.painter();
            if current || response.hovered() {
                p.rect_filled(
                    rect,
                    0,
                    Color::from_white_alpha(if response.hovered() { HOVER } else { 10 }),
                );
            }
            if current {
                p.rect_filled(
                    egui::Rect::from_min_size(rect.min, vec2(2., rect.height())),
                    0,
                    AMBER,
                );
            }
            let title = if current {
                text(label, 15.).extra_letter_spacing(1.2)
            } else {
                caption(label, 15., 0.08)
            };
            let galley = egui::WidgetText::from(title.color(if current || response.hovered() {
                Color::WHITE
            } else {
                BODY
            }))
            .into_galley(
                ui,
                Some(egui::TextWrapMode::Extend),
                width,
                egui::TextStyle::Body,
            );
            let start = rect.left_center() + vec2(24., 0.);
            if page == Page::Updates && self.offer.is_some() {
                p.circle_filled(start + vec2(galley.size().x + 12., 0.), 4., BRIGHT);
            } else if page == Page::Updates
                && let Some(percent) = self.transfer.percent()
            {
                p.text(
                    rect.right_center() - vec2(24., 0.),
                    egui::Align2::RIGHT_CENTER,
                    percent,
                    egui::FontId::monospace(12.),
                    AMBER,
                );
            }
            p.galley(
                start - vec2(0., galley.size().y / 2.),
                galley,
                if current || response.hovered() {
                    Color::WHITE
                } else {
                    BODY
                },
            );
            if response.clicked() {
                self.page = page;
                if page == Page::Controls {
                    self.keyboard_mouse.reload();
                }
                self.confirmation = None;
            }
        }
        ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
            ui.add_space(20.);
            egui::Frame::NONE
                .inner_margin(egui::Margin::symmetric(24, 0))
                .show(ui, |ui| {
                    ui.set_width(logo_width);
                    ui.label(
                        RichText::new(format!("{}\n{}", self.install.version, mercs_net::BUILD))
                            .monospace()
                            .size(11.)
                            .color(MUTED),
                    );
                    ui.add_space(12.);
                    if ui
                        .add_enabled(
                            !self.occupied(),
                            egui::Button::new(text("QUIT", 15.)).min_size(vec2(69., 36.)),
                        )
                        .on_disabled_hover_text(self.waits().unwrap_or("OpenMercs is at work."))
                        .clicked()
                    {
                        self.quit = true;
                    }
                });
        });
    }

    fn display_name(&self) -> String {
        let display = self.state.display.split("  /  ").next().unwrap_or_default();
        if display.is_empty() {
            return "Display settings unavailable".into();
        }
        display.replacen("  ", ", ", 1)
    }

    fn band(&mut self, ui: &mut Ui, compact: bool, pad: f32) {
        let (band, _) = ui.allocate_exact_size(
            vec2(ui.available_width(), if compact { 236. } else { 320. }),
            egui::Sense::hover(),
        );
        let scale = (band.size() / self.art.size_vec2()).max_elem();
        let crop = band.size() / (self.art.size_vec2() * scale);
        let uv = egui::Rect::from_min_size(pos2((1. - crop.x) * 0.7, (1. - crop.y) * 0.26), crop);
        let p = ui.painter();
        p.image(self.art.id(), band, uv, Color::WHITE);
        let clear = Color::TRANSPARENT;
        let shade = FIELD.gamma_multiply(0.85);
        gradient(
            p,
            egui::Rect {
                min: band.lerp_inside(vec2(0., 0.30)),
                ..band
            },
            [clear, clear, FIELD, FIELD],
        );
        gradient(
            p,
            egui::Rect {
                max: band.lerp_inside(vec2(0.55, 1.)),
                ..band
            },
            [shade, clear, clear, shade],
        );
        let size = if compact {
            vec2(180., 52.)
        } else {
            vec2(220., 60.)
        };
        let button = egui::Rect::from_min_size(band.left_bottom() + vec2(pad, -size.y - 28.), size);
        let active = !self.busy() && self.lease.is_some() && self.dialog.is_none();
        let ready = self.media.usable;
        let label = if self.running() {
            "RUNNING"
        } else if self.initial {
            "CHECKING"
        } else if ready {
            "PLAY"
        } else {
            "FIND IT"
        };
        let line = if self.initial {
            "Checking your game files…".into()
        } else if !ready {
            "Show OpenMercs where your game is.".into()
        } else {
            format!(
                "{:?} rules. {}.\n{:?} soundtrack.",
                self.machine.preset,
                self.display_name(),
                self.machine.soundtrack
            )
        };
        let action = ui.interact(
            button,
            ui.id().with("play"),
            if active {
                egui::Sense::click()
            } else {
                egui::Sense::hover()
            },
        );
        let fill = if !active {
            FIELD.gamma_multiply(0.7)
        } else if action.is_pointer_button_down_on() {
            DIM
        } else if action.hovered() {
            BRIGHT
        } else {
            AMBER
        };
        p.rect_filled(button, 4, fill);
        if !active {
            p.rect_stroke(
                button,
                4,
                (1., Color::from_white_alpha(31)),
                egui::StrokeKind::Inside,
            );
        }
        let font_size = if compact { 24. } else { 28. };
        let title = text(label, font_size)
            .extra_letter_spacing(font_size * 0.14)
            .color(if active { INK } else { MUTED });
        let galley = egui::WidgetText::from(title).into_galley(
            ui,
            Some(egui::TextWrapMode::Extend),
            size.x,
            egui::TextStyle::Body,
        );
        p.galley(
            button.center() - galley.size() / 2.,
            galley,
            if active { INK } else { MUTED },
        );
        let line = RichText::new(line).size(16.).line_height(Some(23.));
        let galley = egui::WidgetText::from(line).into_galley(
            ui,
            Some(egui::TextWrapMode::Wrap),
            300.,
            egui::TextStyle::Body,
        );
        p.galley(
            button.right_center() + vec2(28., -galley.size().y / 2.),
            galley,
            TEXT,
        );
        if self.focus && active {
            action.request_focus();
            self.focus = false;
        }
        if active && action.clicked() {
            self.play("play");
        }
        if ready {
            let vr = egui::Rect::from_center_size(
                pos2(band.right() - pad - 66., button.center().y),
                vec2(132., 36.),
            );
            // An overlay must never advance the scroll cursor back into the band.
            let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(vr));
            if ui
                .add_enabled(
                    active,
                    egui::Button::new(caption("PLAY IN STEAMVR", 14., 0.08)).min_size(vr.size()),
                )
                .on_hover_text(if cfg!(windows) {
                    "Start SteamVR and connect your headset. This launch keeps your system default unchanged."
                } else {
                    "Set SteamVR as your active OpenXR runtime first."
                })
                .clicked()
            {
                self.play("vr");
            }
        }
    }

    /// Do what a button on the strip said.
    fn ask(&mut self, pressed: Option<(Ask, egui::Id)>) {
        match pressed {
            Some((Ask::Cancel, id)) => self.ask_confirmation("cancel", id),
            Some((Ask::Pause, _)) => {
                self.transfer.order(Ask::Pause);
            }
            Some((Ask::Resume, _)) => self.updater("check"),
            None => {}
        }
    }

    /// A download under way or held, on Home. PLAY above it stays available.
    fn update_strip(&mut self, ui: &mut Ui, gap: f32) {
        if !self.transfer.visible() || self.offer.is_some() {
            return;
        }
        ui.add_space(gap);
        let strip = egui::Frame::NONE
            .fill(Color::from_white_alpha(10))
            .stroke((1., Color::from_white_alpha(36)))
            .corner_radius(6)
            .inner_margin(egui::Margin::symmetric(14, 10))
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                self.transfer.draw(ui).flatten()
            });
        self.ask(strip.inner);
        #[cfg(test)]
        ui.ctx()
            .data_mut(|d| d.insert_temp(egui::Id::new("review-update"), strip.response.rect));
    }

    fn banner(&mut self, ui: &mut Ui, page: Page, gap: f32) {
        #[derive(PartialEq)]
        enum Action {
            None,
            Dismiss,
            Crash,
            Graphics,
            Update,
        }
        let home = page == Page::Home;
        let (tone, message, action) = if self.initial || self.finding {
            (BRIGHT, "Checking your game files…".into(), Action::None)
        } else if !self.notice.is_empty() {
            (
                if self.lease.is_none() { BAD } else { AMBER },
                self.notice.clone(),
                if self.lease.is_some() {
                    Action::Dismiss
                } else {
                    Action::None
                },
            )
        } else if !home {
            return;
        } else if !self.media.usable {
            let message = if self.original.is_empty() {
                "Choose the original Mercenaries folder.".into()
            } else {
                format!(
                    "The original game could not be verified at {}.",
                    middle(&self.original, 68)
                )
            };
            (BAD, message, Action::None)
        } else if self.failure == Some(Failure::Crash) {
            (
                AMBER,
                "OpenMercs did not close properly last time.".into(),
                Action::Crash,
            )
        } else if self.failure == Some(Failure::Graphics) {
            (
                BAD,
                "OpenMercs could not start on this graphics hardware.".into(),
                Action::Graphics,
            )
        } else if self.running() {
            (BRIGHT, "OpenMercs is running.".into(), Action::None)
        } else if let Some(offer) = &self.offer {
            (BRIGHT, offer.summary(), Action::Update)
        } else if !self.state.overrides.is_empty() {
            (AMBER, self.state.overrides.clone(), Action::None)
        } else {
            return;
        };
        if home {
            ui.add_space(gap);
        }
        let (fill, stroke) = if tone == BRIGHT {
            (Color::from_white_alpha(10), Color::from_white_alpha(36))
        } else {
            (tone.gamma_multiply(0.08), tone.gamma_multiply(0.4))
        };
        egui::Frame::NONE
            .fill(fill)
            .stroke((1., stroke))
            .corner_radius(6)
            .inner_margin(egui::Margin {
                left: 14,
                right: 8,
                top: 8,
                bottom: 8,
            })
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.spacing_mut().interact_size.y = 32.;
                ui.spacing_mut().button_padding = vec2(12., 4.);
                let buttons = match action {
                    Action::None => 0.,
                    Action::Dismiss => 42.,
                    Action::Crash => 186.,
                    Action::Graphics => 430.,
                    Action::Update => 310.,
                };
                ui.horizontal(|ui| {
                    let (dot, _) = ui.allocate_exact_size(vec2(8., 8.), egui::Sense::hover());
                    ui.painter().circle_filled(dot.center(), 4., tone);
                    let width = (ui.available_width() - buttons).max(140.);
                    ui.allocate_ui_with_layout(
                        vec2(width, 20.),
                        egui::Layout::left_to_right(egui::Align::Center),
                        |ui| {
                            ui.set_min_width(width);
                            ui.add(
                                egui::Label::new(
                                    RichText::new(message).size(14.).line_height(Some(20.)),
                                )
                                .wrap(),
                            );
                        },
                    );
                    if action == Action::None {
                        return;
                    }
                    ui.add_enabled_ui(!self.busy() && self.dialog.is_none(), |ui| {
                        let button =
                            |ui: &mut Ui, label: &str| ui.button(text(label, 14.)).clicked();
                        if action == Action::Crash && button(ui, "MAKE A REPORT") {
                            self.page = Page::Report;
                        }
                        if action == Action::Graphics {
                            let software = self.state.rows.iter().find_map(|row| {
                                if row.id == "Renderer"
                                    && row.locked.is_none()
                                    && let Control::Choices(options, at) = &row.control
                                {
                                    return options
                                        .iter()
                                        .position(|s| s == "SOFTWARE")
                                        .filter(|i| Some(*i) != *at);
                                }
                                None
                            });
                            if let Some(index) = software {
                                if button(ui, "TRY THE SOFTWARE RENDERER") {
                                    self.failure = None;
                                    self.request(Request::Graphics {
                                        id: "Renderer".into(),
                                        change: Change::Choice(index),
                                    });
                                }
                            } else if button(ui, "DISPLAY") {
                                self.page = Page::Display;
                            }
                            if let Some(logs) = &self.state.logs
                                && button(ui, "OPEN THE LOGS FOLDER")
                                && let Err(e) = open_folder(logs)
                            {
                                self.notice = e;
                            }
                        }
                        if action == Action::Update {
                            let still = self.server.is_none();
                            if ui
                                .add_enabled_ui(still, |ui| button(ui, "RESTART TO FINISH"))
                                .inner
                            {
                                self.page = Page::Updates;
                                self.confirmation = Some("apply");
                                self.modal_opening = true;
                            }
                            if button(ui, "VIEW UPDATE") {
                                self.page = Page::Updates;
                            }
                        }
                        if matches!(action, Action::Crash | Action::Dismiss)
                            && ui
                                .add_sized([32., 32.], egui::Button::new("×").frame(false))
                                .on_hover_text("Dismiss")
                                .clicked()
                        {
                            if action == Action::Crash {
                                self.failure = None;
                            } else {
                                self.notice.clear();
                            }
                            self.focus = home;
                        }
                    });
                });
            });
    }

    /// **The message from the team** (`crate::news`), under whatever the
    /// launcher itself has to say. PLAY above it neither waits nor moves.
    fn message(&mut self, ui: &mut Ui, gap: f32) {
        if self.choice.off {
            return;
        }
        let Some(message) = news::choose(
            &self.messages,
            &self.install.version,
            news::now(),
            &self.choice.dismissed,
        )
        .cloned() else {
            return;
        };
        ui.add_space(gap);
        let (fill, stroke) = if message.important {
            (AMBER.gamma_multiply(0.08), AMBER.gamma_multiply(0.4))
        } else {
            (Color::from_white_alpha(10), Color::from_white_alpha(36))
        };
        let panel = egui::Frame::NONE
            .fill(fill)
            .stroke((1., stroke))
            .corner_radius(6)
            .inner_margin(egui::Margin {
                left: 16,
                right: 8,
                top: 10,
                bottom: 14,
            })
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.horizontal_top(|ui| {
                    let width = (ui.available_width() - 40.).max(140.);
                    ui.allocate_ui_with_layout(
                        vec2(width, 0.),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| {
                            ui.set_width(width);
                            ui.spacing_mut().item_spacing.y = 6.;
                            ui.add_space(4.);
                            let tone = if message.important { BRIGHT } else { TEXT };
                            ui.add(egui::Label::new(text(&message.title, 17.).color(tone)).wrap());
                            if !message.text.is_empty() {
                                let body = RichText::new(&message.text).size(14.);
                                let body = body.line_height(Some(20.)).color(BODY);
                                ui.add(egui::Label::new(body).wrap());
                            }
                            if let Some(link) = &message.link {
                                ui.add_space(2.);
                                let label = format!("{} ›", link.label);
                                let go = ui
                                    .add(
                                        egui::Label::new(caption(&label, 13., 0.1).color(AMBER))
                                            .sense(egui::Sense::click()),
                                    )
                                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                                    .on_hover_text(&link.url);
                                if go.clicked()
                                    && let Err(e) = open_page(&link.url)
                                {
                                    self.notice = e;
                                }
                            }
                        },
                    );
                    let away = ui
                        .add_sized([32., 32.], egui::Button::new("×").frame(false))
                        .on_hover_text("Dismiss");
                    if away.clicked() {
                        self.choice.dismissed.clone_from(&message.id);
                        // Not kept is gone for this visit all the same.
                        let _ = self.choice.save();
                        self.focus = true;
                    }
                });
            });
        ui.ctx()
            .data_mut(|d| d.insert_temp(egui::Id::new("review-message"), panel.response.rect));
    }

    fn summary(&mut self, ui: &mut Ui, small: bool) {
        let columns = if small { 2 } else { 4 };
        let path = self
            .media
            .archive
            .parent()
            .map(|path| path.display().to_string())
            .unwrap_or_default();
        let edition = if !self.media.usable {
            "Choose game files"
        } else if let Some(edition) = &self.media.edition {
            edition.as_str()
        } else if self.media.tested {
            "Mercenaries Titanium, found at"
        } else {
            "Untested edition, found at"
        };
        let items = [
            (
                "THE ORIGINAL",
                edition.to_string(),
                Page::Files,
                "GAME FILES ›",
            ),
            (
                "SOUNDTRACK",
                format!("{:?} soundtrack", self.machine.soundtrack),
                Page::Sound,
                "SOUNDTRACK ›",
            ),
            ("DISPLAY", self.display_name(), Page::Display, "DISPLAY ›"),
            (
                "CONTROLS",
                "Keyboard, mouse and controllers".to_owned(),
                Page::Controls,
                "CONTROLS ›",
            ),
        ];
        ui.spacing_mut().item_spacing = vec2(32., 20.);
        for row in items.chunks(columns) {
            ui.columns(columns, |cells| {
                for (cell, (title, value, page, link)) in cells.iter_mut().zip(row) {
                    cell.spacing_mut().item_spacing.y = 0.;
                    let (rule, _) = cell.allocate_exact_size(
                        vec2(cell.available_width(), 1.),
                        egui::Sense::hover(),
                    );
                    cell.painter()
                        .rect_filled(rule, 0, Color::from_white_alpha(26));
                    cell.add_space(14.);
                    let original = *page == Page::Files;
                    let label = caption(title, 13., 0.14).color(DIM).line_height(Some(16.));
                    if original {
                        cell.spacing_mut().interact_size.y = 16.;
                        cell.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 8.;
                            let (dot, _) =
                                ui.allocate_exact_size(vec2(8., 8.), egui::Sense::hover());
                            ui.painter().circle_filled(
                                dot.center(),
                                4.,
                                if self.media.usable { GOOD } else { BAD },
                            );
                            ui.label(label);
                        });
                    } else {
                        cell.label(label);
                    }
                    cell.add_space(6.);
                    cell.label(RichText::new(value).size(15.).line_height(Some(21.)));
                    if original && !path.is_empty() {
                        let limit = (cell.available_width() / 8.).floor() as usize;
                        cell.label(
                            RichText::new(middle(&path, limit))
                                .monospace()
                                .size(12.)
                                .line_height(Some(21.)),
                        )
                        .on_hover_text(&path);
                    }
                    cell.add_space(6.);
                    if cell
                        .add(
                            egui::Label::new(caption(link, 13., 0.1).color(AMBER))
                                .sense(egui::Sense::click()),
                        )
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .clicked()
                    {
                        self.page = *page;
                        if self.page == Page::Controls {
                            self.keyboard_mouse.reload();
                        }
                    }
                }
            });
        }
    }
}

fn open_folder(path: &Path) -> Result<(), String> {
    #[cfg(windows)]
    let opener = "explorer.exe";
    #[cfg(target_os = "macos")]
    let opener = "open";
    #[cfg(all(unix, not(target_os = "macos")))]
    let opener = "xdg-open";
    let path = path.canonicalize().map_err(|e| e.to_string())?;
    if !path.is_dir() {
        return Err("Folder not found".into());
    }
    std::process::Command::new(opener)
        .arg(path)
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// Opens one of the project's own pages in the player's browser.
fn open_page(url: &str) -> Result<(), String> {
    // The guide's address ends with the place in it, which a message's link
    // may not have: the part before it is held to the same rule.
    let (page, place) = url.split_once('#').unwrap_or((url, ""));
    let plain = |c: char| c.is_ascii_alphanumeric() || c == '-';
    if !news::allowed(page) || !place.chars().all(plain) {
        return Err("That link does not lead to OpenMercs.".into());
    }
    to_browser(url).map_err(|()| format!("Your browser could not be opened. The page is {url}"))
}

/// The system is asked itself: what Explorer makes of an address with a
/// place at its end is its own affair.
#[cfg(windows)]
fn to_browser(url: &str) -> Result<(), ()> {
    use std::ffi::c_void;
    #[link(name = "shell32")]
    unsafe extern "system" {
        fn ShellExecuteW(
            owner: *mut c_void,
            verb: *const u16,
            file: *const u16,
            words: *const u16,
            folder: *const u16,
            show: i32,
        ) -> isize;
    }
    let wide = |text: &str| text.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let (verb, file) = (wide("open"), wide(url));
    // SAFETY: both strings end with a zero and live through the call.
    let result = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            verb.as_ptr(),
            file.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            1,
        )
    };
    // Up to 32 is a fault, by its own rule.
    if result > 32 { Ok(()) } else { Err(()) }
}

#[cfg(not(windows))]
fn to_browser(url: &str) -> Result<(), ()> {
    let opener = if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    std::process::Command::new(opener)
        .arg(url)
        .spawn()
        .map(|_| ())
        .map_err(|_| ())
}

fn render(install: &Install, messages: Vec<news::Message>, w: u32, h: u32) -> image::RgbaImage {
    let mut host = crate::ui::UiHost::new();
    host.set_reference_height(h as f32);
    let mut pages = Pages::new(install.clone(), host.context());
    pages.lease = std::env::current_exe()
        .ok()
        .and_then(|p| File::open(p).ok());
    pages.media.usable = true;
    pages.media.tested = true;
    pages.media.archive = PathBuf::from("Mercenaries/MW2.PRJ");
    pages.state.bindings = vec![(String::new(), String::new()); 31];
    pages.state.display = "Fullscreen  1920 x 1080  /  Hardware".into();
    pages.messages = messages;
    let mut frame = mercs_render::raster::Framebuffer::new(w, h);
    for _ in 0..2 {
        let (paint, _) = host.run((w, h), |ctx| pages.draw(ctx));
        frame.clear_transparent();
        paint.paint(&mut frame);
    }
    image::RgbaImage::from_raw(w, h, frame.colour.into_flattened()).unwrap()
}

/// Render the exact same Home paint with fixed sample data, offline. With a
/// message file (`crate::news`), as a player of this version would see it now;
/// a fault in the file is an error, so it is found before it is published.
pub fn snapshot(install: &Install, path: &str, messages: Option<&str>) -> Result<(), String> {
    let messages = match messages {
        None => Vec::new(),
        Some(file) => {
            let bytes = std::fs::read(file).map_err(|e| format!("{file}: {e}"))?;
            let (good, faults) = news::read(&bytes)?;
            if !faults.is_empty() {
                return Err(faults.join("\n"));
            }
            good
        }
    };
    let (w, h) = if path.ends_with("960.png") {
        (960, 600)
    } else {
        (1280, 720)
    };
    render(install, messages, w, h)
        .save(path)
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn home_and_addons_review_both_sizes() {
        use egui::{Event, Key};
        assert!(open_page("https://openmercs.com.example/#a").is_err());
        assert!(open_page("https://openmercs.com/guides/x#a b").is_err());
        for (w, h) in [(960, 600), (1280, 720)] {
            let mut host = crate::ui::UiHost::new();
            host.set_reference_height(h as f32);
            let mut pages = Pages::new(Install::here().unwrap(), host.context());
            pages.lease = Some(File::open(std::env::current_exe().unwrap()).unwrap());
            pages.media.usable = true;
            pages.media.tested = true;
            pages.media.archive = "Mercenaries/MW2.PRJ".into();
            pages.state.display = "Fullscreen  1920 x 1080  /  Hardware".into();
            let frame = |host: &mut crate::ui::UiHost, pages: &mut Pages, name: &str| {
                let mut frame = mercs_render::raster::Framebuffer::new(w, h);
                for _ in 0..2 {
                    let (paint, _) = host.run((w, h), |ctx| pages.draw(ctx));
                    frame.clear_transparent();
                    paint.paint(&mut frame);
                }
                let pixel = frame.colour[24 * w as usize + 12];
                if let Some(dir) = std::env::var_os("MERCS_REVIEW_UI") {
                    let image =
                        image::RgbaImage::from_raw(w, h, frame.colour.into_flattened()).unwrap();
                    image
                        .save(PathBuf::from(dir).join(format!("{w}-{name}.png")))
                        .unwrap();
                }
                pixel
            };
            pages.page = Page::Files;
            pages.setup = Some(Stage::Folder);
            pages.original = "Mercenaries.iso".into();
            frame(&mut host, &mut pages, "disc-import");
            pages.setup = None;
            pages.original.clear();
            pages.page = Page::Controls;
            frame(&mut host, &mut pages, "keyboard-mouse");
            pages.page = Page::About;
            frame(&mut host, &mut pages, "about");
            pages.license = Some(mercs_shell::about::License::Engine);
            frame(&mut host, &mut pages, "gpl");
            pages.license = None;
            pages.page = Page::Home;
            let rest = frame(&mut host, &mut pages, "rest");
            let point = pos2(54., 31.);
            let click = |pressed| Event::PointerButton {
                pos: point,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: Default::default(),
            };
            host.push_event(Event::PointerMoved(point));
            let hover = frame(&mut host, &mut pages, "hover");
            assert_ne!(rest, hover);
            host.push_event(Event::PointerGone);
            assert_eq!(frame(&mut host, &mut pages, "exit"), rest);
            pages.page = Page::Sound;
            frame(&mut host, &mut pages, "sound");
            host.push_event(Event::PointerMoved(point));
            assert_eq!(frame(&mut host, &mut pages, "sound-hover"), hover);
            let (tx, rx) = mpsc::channel();
            pages.dialog = Some((Page::Sound, rx));
            host.push_key(Key::Escape);
            frame(&mut host, &mut pages, "blocked");
            assert_eq!(pages.page, Page::Sound);
            tx.send(Chosen::Cancelled).unwrap();
            pages.poll();
            frame(&mut host, &mut pages, "cancelled");
            for pressed in [true, false] {
                host.push_event(click(pressed));
                frame(&mut host, &mut pages, "click");
            }
            assert_eq!(pages.page, Page::Home);
            pages.page = Page::Sound;
            host.push_event(Event::PointerGone);
            frame(&mut host, &mut pages, "sound");
            let id = host
                .context()
                .data(|d| d.get_temp::<egui::Id>(egui::Id::new("review-home")))
                .unwrap();
            host.context().memory_mut(|m| m.request_focus(id));
            frame(&mut host, &mut pages, "focus");
            assert_eq!(host.context().memory(|m| m.focused()), Some(id));
            host.push_key(Key::Enter);
            frame(&mut host, &mut pages, "enter");
            assert_eq!(pages.page, Page::Home);
            pages.page = Page::Sound;
            host.push_key(Key::Escape);
            frame(&mut host, &mut pages, "escape");
            assert_eq!(pages.page, Page::Home);
            pages.state.texture_preparation = true;
            for (name, n) in [
                ("cold", 0),
                ("partial", 11),
                ("running", 33),
                ("complete", 64),
            ] {
                pages.textures.fixture(n, 64, name == "running");
                frame(&mut host, &mut pages, name);
                assert_eq!(pages.busy(), name == "running");
            }
            pages.page = Page::Addons;
            pages.addons.fixture();
            pages.dropped("harbor-lagoon-v1.0.0.zip".into());
            let source = pages.source.clone();
            let (tx, rx) = mpsc::channel();
            pages.dialog = Some((Page::Addons, rx));
            tx.send(Chosen::Cancelled).unwrap();
            pages.poll();
            assert_eq!(pages.source, source);
            frame(&mut host, &mut pages, "addons");
        }
    }

    /// The process the tests below start in place of the client: it lives
    /// until its standard input closes. Run as a test it does nothing.
    #[test]
    fn stand_in() {
        if std::env::var_os("MERCS_STAND_IN").is_some() {
            for _ in std::io::stdin().lines() {}
        }
    }

    fn stand_in_command() -> std::process::Command {
        let mut command = std::process::Command::new(std::env::current_exe().unwrap());
        command
            .args(["--exact", "pages::tests::stand_in"])
            .env("MERCS_STAND_IN", "1")
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::null());
        command
    }

    /// What `play` leaves behind for the game.
    fn start_game(pages: &mut Pages) {
        let lease = GameLock::launcher(&pages.install).unwrap();
        pages.child = Some((stand_in_command().spawn().unwrap(), lease));
    }

    /// What `play("server")` leaves behind, and the file it speaks through.
    fn start_server(pages: &mut Pages, name: &str) -> PathBuf {
        let file = std::env::temp_dir().join(format!("server-{name}-{}.json", std::process::id()));
        let lease = GameLock::launcher(&pages.install).unwrap();
        pages.server = Some(Server::start(stand_in_command(), lease, file.clone()).unwrap());
        file
    }

    /// As the last frame drew it, then the launcher's look at its children.
    fn until(pages: &mut Pages, what: impl Fn(&Pages) -> bool) {
        let start = std::time::Instant::now();
        while !what(pages) {
            assert!(start.elapsed().as_secs() < 30, "waited in vain");
            pages.poll();
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        // The game's end asks the client for its settings: there is none here.
        pages.job = None;
    }

    fn server_test_pages(ctx: &egui::Context) -> Pages {
        let mut pages = Pages::new(Install::here().unwrap(), ctx);
        pages.lease = Some(File::open(std::env::current_exe().unwrap()).unwrap());
        pages.media.usable = true;
        pages.media.tested = true;
        pages.media.archive = "Mercenaries/MW2.PRJ".into();
        pages.state.display = "Fullscreen  1920 x 1080  /  Hardware".into();
        pages
    }

    /// **A game and a server, in each order of starting and ending** (ADR
    /// 0340): the server alone takes nothing of PLAY; a change to the
    /// installation waits for both and is told which; `running`, by which the
    /// window goes down and comes back, is the game's alone.
    #[test]
    fn a_game_and_a_server_start_and_end_in_any_order() {
        const GAME: Option<&str> = Some("Close the game first.");
        const SERVER: Option<&str> = Some("Close the server window first.");
        const BOTH: Option<&str> = Some("Close the game and the server window first.");
        for (server_first, server_ends_first) in
            [(true, true), (true, false), (false, true), (false, false)]
        {
            let mut pages = server_test_pages(&egui::Context::default());
            assert!(pages.free() && pages.still() && pages.may_close());
            if server_first {
                start_server(&mut pages, "order");
                assert!(!pages.running() && !pages.busy() && pages.free());
                assert!(!pages.still() && pages.occupied());
                assert_eq!(pages.waits(), SERVER);
                start_game(&mut pages);
            } else {
                start_game(&mut pages);
                assert!(pages.running() && !pages.free() && !pages.working());
                assert_eq!(pages.waits(), GAME);
                start_server(&mut pages, "order");
            }
            assert!(pages.running() && !pages.free() && !pages.still());
            assert_eq!(pages.waits(), BOTH);
            assert!(!pages.may_close());
            assert!(pages.notice.contains(BOTH.unwrap()), "{}", pages.notice);
            if server_ends_first {
                pages.server.as_mut().unwrap().let_go();
                until(&mut pages, |p| p.server.is_none());
                assert!(pages.running(), "the server's end took the game's place");
                assert_eq!((pages.waits(), &*pages.notice), (GAME, ""));
            }
            drop(pages.child.as_mut().unwrap().0.stdin.take());
            until(&mut pages, |p| p.child.is_none());
            assert!(!pages.running() && pages.free(), "PLAY did not come back");
            if !server_ends_first {
                assert_eq!(pages.waits(), SERVER);
                assert!(!pages.may_close());
                assert!(pages.notice.contains(SERVER.unwrap()));
                pages.server.as_mut().unwrap().let_go();
                until(&mut pages, |p| p.server.is_none());
                assert_eq!(pages.notice, "");
            }
            assert!(pages.still() && pages.may_close());
        }
    }

    /// **What the server holds up, and what it says**: an update is not
    /// installed, no other game files are chosen, a second server is not
    /// started; its port and the way in come from the file it writes.
    #[test]
    fn a_server_holds_up_changes_and_says_where_it_is() {
        let mut pages = server_test_pages(&egui::Context::default());
        // Any file there is, and the one an override names.
        pages.media.archive = crate::machine::paths::env_path("MERCS_PRJ")
            .unwrap_or_else(|| std::env::current_exe().unwrap());
        let file = start_server(&mut pages, "says");
        let digest = "f".repeat(64);
        pages.offer = runtime::Offer::parse(&format!("READY {digest} 1.2.0 500")).ok();
        for action in ["apply", "repair", "rollback"] {
            pages.notice.clear();
            pages.updater(action);
            assert_eq!(pages.notice, "Close the server window first.");
            assert!(pages.update.is_none() && pages.offer.is_some(), "{action}");
        }
        pages.choose_folder();
        pages.dropped("elsewhere".into());
        assert!(pages.setup.is_none() && pages.job.is_none() && pages.media.usable);
        assert_eq!(pages.server.as_ref().unwrap().state, ServerState::default());
        // Not open: no way in.
        pages.notice.clear();
        pages.play("my-server");
        assert!(pages.child.is_none() && pages.notice.is_empty());
        let open = ServerState {
            stage: ServerStage::Open,
            join: Some("127.0.0.1:47163".parse().unwrap()),
            fingerprint: "ab".repeat(32),
            password: true,
        };
        std::fs::write(&file, serde_json::to_vec(&open).unwrap()).unwrap();
        assert!(pages.poll(), "its news is not drawn");
        assert!(!pages.poll(), "drawn again with nothing new");
        assert_eq!(pages.server.as_ref().unwrap().state, open);
        // Its password is asked for on its page before anything starts.
        pages.play("my-server");
        assert!(pages.child.is_none() && pages.page == Page::Network);
        assert!(pages.notice.contains("password"), "{}", pages.notice);
        // Half a line is no news and loses nothing.
        std::fs::write(&file, b"{\"stage\":").unwrap();
        assert!(!pages.poll());
        assert_eq!(pages.server.as_ref().unwrap().state, open);
        pages.server.as_mut().unwrap().let_go();
        until(&mut pages, |p| p.server.is_none());
        assert!(!file.exists() && pages.still());
    }

    /// **Home and the server's page**: nothing running, the server alone,
    /// both. PLAY stands where it stood and stays amber beside a server.
    #[test]
    fn the_server_shows_on_home_and_on_its_page() {
        for (w, h) in [(960, 600), (1280, 720)] {
            let mut host = crate::ui::UiHost::new();
            host.set_reference_height(h as f32);
            let mut pages = server_test_pages(host.context());
            pages.focus = false;
            let mut draw = |pages: &mut Pages, name: &str| {
                let strip = egui::Id::new("review-server");
                host.context().data_mut(|d| d.remove::<egui::Rect>(strip));
                let mut frame = mercs_render::raster::Framebuffer::new(w, h);
                for _ in 0..2 {
                    let (paint, _) = host.run((w, h), |ctx| pages.draw(ctx));
                    frame.clear_transparent();
                    paint.paint(&mut frame);
                }
                let play = if h < 680 { (235, 185) } else { (300, 260) };
                let play = frame.colour[(play.1 * w + play.0) as usize];
                if let Some(dir) = std::env::var_os("MERCS_REVIEW_UI") {
                    image::RgbaImage::from_raw(w, h, frame.colour.into_flattened())
                        .unwrap()
                        .save(PathBuf::from(dir).join(format!("{w}-{name}.png")))
                        .unwrap();
                }
                let strip = host.context().data(|d| d.get_temp::<egui::Rect>(strip));
                (strip, play == AMBER.to_array())
            };
            let mut both = |pages: &mut Pages, name: &str| {
                if name == "3-server" {
                    for (page, name) in [
                        (Page::Updates, "updates"),
                        (Page::Files, "files"),
                        (Page::Addons, "addons"),
                    ] {
                        pages.page = page;
                        pages.addons.fixture();
                        draw(pages, &format!("server-{name}"));
                    }
                }
                pages.page = Page::Network;
                draw(pages, &format!("server-page-{name}"));
                pages.page = Page::Home;
                draw(pages, &format!("server-home-{name}"))
            };
            assert_eq!(both(&mut pages, "1-nothing"), (None, true));
            start_server(&mut pages, "shows");
            let (strip, play) = both(&mut pages, "2-window");
            assert!(strip.is_some() && play);
            pages.server.as_mut().unwrap().state = ServerState {
                stage: ServerStage::Open,
                join: Some("127.0.0.1:47100".parse().unwrap()),
                ..Default::default()
            };
            let (strip, play) = both(&mut pages, "3-server");
            assert!(play, "a server took PLAY away");
            let strip = strip.unwrap();
            assert!(
                strip.width() > 600. && strip.bottom() < h as f32,
                "{strip:?}"
            );
            pages.server.as_mut().unwrap().state.password = true;
            both(&mut pages, "4-password");
            pages.server.as_mut().unwrap().state.password = false;
            start_game(&mut pages);
            let (strip, play) = both(&mut pages, "5-both");
            assert!(strip.is_some() && !play);
            drop(pages.child.as_mut().unwrap().0.stdin.take());
            pages.server.as_mut().unwrap().let_go();
            until(&mut pages, |p| p.child.is_none() && p.server.is_none());
        }
    }

    /// **The team's message**: under PLAY, which stays where it was and ready;
    /// gone for good by its ×; not there when the player wants none.
    #[test]
    fn a_message_shows_under_play_until_it_is_put_away() {
        let sheet = r#"{"schema":1,"messages":[
            {"id":"launch","title":"OpenMercs is here","text":"Thank you for flying with us on day one. If something goes wrong, Report a problem sends us what we need to fix it.\nThe trailer and the full list of what is new are on the website.",
             "link":{"label":"WHAT IS NEW","url":"https://openmercs.com/news"}}]}"#;
        let warning = r#"{"schema":1,"messages":[
            {"id":"down","important":true,"title":"Multiplayer is down for an hour","text":"The server list is being moved. Single player is not affected."}]}"#;
        for (w, h) in [(960, 600), (1280, 720)] {
            let mut host = crate::ui::UiHost::new();
            host.set_reference_height(h as f32);
            let mut pages = Pages::new(Install::here().unwrap(), host.context());
            pages.lease = Some(File::open(std::env::current_exe().unwrap()).unwrap());
            pages.media.usable = true;
            pages.media.tested = true;
            pages.media.archive = "Mercenaries/MW2.PRJ".into();
            pages.state.display = "Fullscreen  1920 x 1080  /  Hardware".into();
            let draw = |host: &mut crate::ui::UiHost, pages: &mut Pages, name: &str| {
                let panel = egui::Id::new("review-message");
                host.context().data_mut(|d| d.remove::<egui::Rect>(panel));
                let mut frame = mercs_render::raster::Framebuffer::new(w, h);
                for _ in 0..2 {
                    let (paint, _) = host.run((w, h), |ctx| pages.draw(ctx));
                    frame.clear_transparent();
                    paint.paint(&mut frame);
                }
                let band = frame.colour[..(w * if h < 680 { 200 } else { 290 }) as usize].to_vec();
                if let Some(dir) = std::env::var_os("MERCS_REVIEW_UI") {
                    image::RgbaImage::from_raw(w, h, frame.colour.into_flattened())
                        .unwrap()
                        .save(PathBuf::from(dir).join(format!("{w}-{name}.png")))
                        .unwrap();
                }
                (
                    host.context().data(|d| d.get_temp::<egui::Rect>(panel)),
                    band,
                )
            };
            // On its way: nothing is said of it, and PLAY is ready.
            let (_sender, receiver) = mpsc::channel();
            pages.asking = Some(receiver);
            let (panel, play) = draw(&mut host, &mut pages, "message-none");
            assert_eq!(panel, None);
            assert!(!pages.busy() && pages.free(), "looking took PLAY away");
            let (sender, receiver) = mpsc::channel();
            pages.asking = Some(receiver);
            sender
                .send(news::read(sheet.as_bytes()).unwrap().0)
                .unwrap();
            assert!(pages.poll() && pages.asking.is_none());
            let (panel, band) = draw(&mut host, &mut pages, "message");
            let panel = panel.expect("no message on Home");
            assert!(
                panel.width() > 600. && panel.bottom() < h as f32,
                "{panel:?}"
            );
            assert!(band == play, "the message moved or changed PLAY");
            pages.choice.off = true;
            assert_eq!(draw(&mut host, &mut pages, "message-off").0, None);
            pages.choice.off = false;
            // Its ×, pressed. A press lands on what the frame before it drew.
            assert_eq!(draw(&mut host, &mut pages, "message").0, Some(panel));
            let at = panel.right_top() + vec2(-24., 26.);
            for pressed in [true, false] {
                host.push_event(egui::Event::PointerMoved(at));
                host.push_event(egui::Event::PointerButton {
                    pos: at,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: egui::Modifiers::NONE,
                });
                let _ = host.run((w, h), |ctx| pages.draw(ctx));
            }
            assert_eq!(pages.choice.dismissed, "launch");
            assert_eq!(draw(&mut host, &mut pages, "message-away").0, None);
            pages.messages = news::read(warning.as_bytes()).unwrap().0;
            assert!(draw(&mut host, &mut pages, "message-important").0.is_some());
            pages.page = Page::Updates;
            assert_eq!(draw(&mut host, &mut pages, "message-switch").0, None);
        }
    }

    #[test]
    fn a_running_download_shows_on_home_and_updates_and_leaves_play_alone() {
        const TOTAL: u64 = 3_126_319_623;
        for (w, h) in [(960, 600), (1280, 720)] {
            let mut host = crate::ui::UiHost::new();
            host.set_reference_height(h as f32);
            let mut pages = Pages::new(Install::here().unwrap(), host.context());
            pages.lease = Some(File::open(std::env::current_exe().unwrap()).unwrap());
            pages.media.usable = true;
            pages.media.tested = true;
            pages.media.archive = "Mercenaries/MW2.PRJ".into();
            pages.state.display = "Fullscreen  1920 x 1080  /  Hardware".into();
            let (_sender, receiver) = mpsc::channel();
            pages.update = Some(("check", receiver));
            pages.status = "Checking for updates…".into();
            let draw = |host: &mut crate::ui::UiHost, pages: &mut Pages, name: &str| {
                let strip = egui::Id::new("review-update");
                host.context().data_mut(|d| d.remove::<egui::Rect>(strip));
                let mut frame = mercs_render::raster::Framebuffer::new(w, h);
                for _ in 0..2 {
                    let (paint, _) = host.run((w, h), |ctx| pages.draw(ctx));
                    frame.clear_transparent();
                    paint.paint(&mut frame);
                }
                if let Some(dir) = std::env::var_os("MERCS_REVIEW_UI") {
                    image::RgbaImage::from_raw(w, h, frame.colour.into_flattened())
                        .unwrap()
                        .save(PathBuf::from(dir).join(format!("{w}-{name}.png")))
                        .unwrap();
                }
                host.context().data(|d| d.get_temp::<egui::Rect>(strip))
            };
            // Looking for an update is not worth a strip on Home.
            assert_eq!(draw(&mut host, &mut pages, "update-checking"), None);
            pages
                .transfer
                .fixture("download", 1_244_000_000, TOTAL, 8_400_000);
            let strip = draw(&mut host, &mut pages, "update-home").expect("no strip on Home");
            assert!(
                strip.width() > 600. && strip.bottom() < h as f32,
                "{strip:?}"
            );
            assert!(!pages.busy(), "a download took PLAY away");
            pages.transfer.fixture("unpack", 1_610_612_736, TOTAL, 0);
            assert!(draw(&mut host, &mut pages, "update-unpacking").is_some());
            pages.page = Page::Updates;
            pages
                .transfer
                .fixture("download", 1_244_000_000, TOTAL, 8_400_000);
            assert_eq!(draw(&mut host, &mut pages, "update-page"), None);
            pages.transfer.fixture("download", 1_244_000_000, TOTAL, 0);
            draw(&mut host, &mut pages, "update-stalled");
            pages.update = None;
            pages.page = Page::Home;
            pages.transfer.fixture("paused", 1_244_000_000, TOTAL, 0);
            assert!(draw(&mut host, &mut pages, "update-paused").is_some());
            pages.confirmation = Some("cancel");
            draw(&mut host, &mut pages, "update-cancel-asked");
            pages.confirmation = None;
            pages.transfer.fixture("stopped", 0, TOTAL, 0);
            assert!(draw(&mut host, &mut pages, "update-cancelled").is_some());
            pages.transfer.fixture("download", 1_244_000_000, TOTAL, 0);
            let why = "OpenMercs setup: The download stopped: Could not resolve host: api.github.com. What has arrived is kept.";
            pages.transfer.end(1, why);
            assert!(draw(&mut host, &mut pages, "update-broken").is_some());
            pages.page = Page::Updates;
            pages.update = Some(("apply", mpsc::channel().1));
            let _ends = pages.transfer.begin("apply");
            pages.transfer.fixture("verify", 2_100_000_000, TOTAL, 0);
            draw(&mut host, &mut pages, "update-installing");
            assert!(pages.busy());
        }
    }

    #[test]
    fn the_download_buttons_work_on_both_pages_and_while_the_launcher_is_busy() {
        use egui::{Event, Modifiers, PointerButton};
        for page in [Page::Home, Page::Updates] {
            let mut host = crate::ui::UiHost::new();
            host.set_reference_height(600.);
            let mut pages = Pages::new(Install::here().unwrap(), host.context());
            pages.lease = Some(File::open(std::env::current_exe().unwrap()).unwrap());
            pages.media.usable = true;
            pages.page = page;
            // Another worker, as a running game is, rests every other control.
            let (_worker, job) = mpsc::channel();
            pages.job = Some(job);
            assert!(pages.busy());
            let mut click = |pages: &mut Pages, label: &str| {
                for _ in 0..3 {
                    let _ = host.run((960, 600), |ctx| pages.draw(ctx));
                }
                let id = egui::Id::new(label.to_owned());
                let rect = host.context().data(|d| d.get_temp::<egui::Rect>(id));
                let pos = rect.unwrap_or_else(|| panic!("no {label}")).center();
                for pressed in [true, false] {
                    host.push_event(Event::PointerMoved(pos));
                    host.push_event(Event::PointerButton {
                        pos,
                        button: PointerButton::Primary,
                        pressed,
                        modifiers: Modifiers::NONE,
                    });
                    let _ = host.run((960, 600), |ctx| pages.draw(ctx));
                }
            };
            let (_reports, heard) = pages.transfer.begin("check");
            pages.transfer.fixture("download", 1_000, 3_000, 0);
            click(&mut pages, "PAUSE");
            assert_eq!(heard.try_recv(), Ok("pause"));
            pages.transfer.fixture("download", 1_000, 3_000, 0);
            click(&mut pages, "CANCEL");
            assert_eq!(pages.confirmation, Some("cancel"), "nothing was asked");
            assert!(heard.try_recv().is_err(), "cancelled without asking");
            pages.confirmation = None;
            pages.return_focus = None;
            for (stage, label) in [("paused", "RESUME"), ("stopped", "START DOWNLOAD")] {
                pages.transfer.fixture(stage, 1_000, 3_000, 0);
                pages.update = None;
                click(&mut pages, label);
                assert_eq!(pages.update.as_ref().map(|u| u.0), Some("check"), "{label}");
            }
        }
    }

    #[test]
    fn a_download_that_stops_is_told_and_being_offline_is_not() {
        for started in [false, true] {
            let mut pages = Pages::new(Install::here().unwrap(), &egui::Context::default());
            let (sender, receiver) = mpsc::channel();
            pages.update = Some(("check", receiver));
            if started {
                pages.transfer.fixture("download", 5, 500, 100);
            }
            let text = "OpenMercs setup: The download stopped: too slow.".into();
            sender.send(Ok(Output { code: 1, text })).unwrap();
            assert!(pages.poll());
            assert!(pages.status.contains("too slow") && pages.offer.is_none());
            assert_eq!(pages.transfer.visible(), started);
            assert!(pages.notice.is_empty());
        }
    }

    #[test]
    fn a_finished_check_clears_the_progress_and_offers_the_update() {
        let mut pages = Pages::new(Install::here().unwrap(), &egui::Context::default());
        let (sender, receiver) = mpsc::channel();
        pages.update = Some(("check", receiver));
        pages.transfer.fixture("download", 500, 500, 100);
        let text = format!("READY {} 1.0.2 500", "f".repeat(64));
        sender.send(Ok(Output { code: 10, text })).unwrap();
        assert!(pages.poll());
        assert!(pages.offer.is_some() && pages.transfer.percent().is_none());
    }

    #[test]
    fn health_requires_both_signals_once_in_either_order() {
        for frame_first in [false, true] {
            let mut startup = Startup::default();
            assert!(!startup.ready());
            startup.presented = frame_first;
            startup.state = !frame_first;
            assert!(!startup.ready());
            startup.presented = true;
            startup.state = true;
            assert!(startup.ready());
            assert!(!startup.ready());
        }
    }
    #[test]
    fn a_staging_check_keeps_play_available_and_cannot_be_replaced() {
        let mut pages = Pages::new(Install::here().unwrap(), &egui::Context::default());
        let (sender, receiver) = mpsc::channel();
        pages.update = Some(("check", receiver));
        assert!(!pages.busy());
        pages.updater("check");
        pages.updater("apply");
        assert!(!pages.busy());
        let digest = "f".repeat(64);
        sender
            .send(Ok(Output {
                code: 10,
                text: format!("READY {digest} 1.2.0 500"),
            }))
            .unwrap();
        assert!(pages.poll());
        assert!(pages.status.contains("500 bytes"));
        assert_eq!(pages.offer.unwrap().digest, digest);
    }

    #[test]
    fn keyboard_activates_summary_and_returns_home() {
        let mut host = crate::ui::UiHost::new();
        host.set_reference_height(600.);
        let mut pages = Pages::new(Install::here().unwrap(), host.context());
        pages.lease = Some(File::open(std::env::current_exe().unwrap()).unwrap());
        pages.media.usable = true;
        let mut step = |key: Option<egui::Key>| {
            if let Some(key) = key {
                host.push_key(key);
            }
            for _ in 0..2 {
                let _ = host.run((960, 600), |ctx| pages.draw(ctx));
            }
            let rect = host
                .context()
                .memory(|m| m.focused())
                .and_then(|id| host.context().read_response(id))
                .map(|r| r.rect);
            (pages.page, rect)
        };
        let play = step(None).1.unwrap();
        assert_eq!(play.size(), vec2(180., 52.));
        let vr = step(Some(egui::Key::Tab)).1.unwrap();
        assert!(vr.left() > play.right());
        let link = step(Some(egui::Key::Tab)).1.unwrap();
        assert!(link.top() > play.bottom(), "{link:?}");
        assert_eq!(step(Some(egui::Key::Enter)).0, Page::Files);
        assert_eq!(step(Some(egui::Key::Escape)), (Page::Home, Some(play)));
    }

    #[test]
    fn rail_arrows_and_escape_move_between_sections_and_play() {
        let mut host = crate::ui::UiHost::new();
        host.set_reference_height(600.);
        let mut pages = Pages::new(Install::here().unwrap(), host.context());
        pages.lease = Some(File::open(std::env::current_exe().unwrap()).unwrap());
        pages.media.usable = true;
        pages.focus = false;
        let mut step = |key: egui::Key| {
            host.push_key(key);
            for _ in 0..3 {
                let _ = host.run((960, 600), |ctx| pages.draw(ctx));
            }
            let focus = host
                .context()
                .memory(|m| m.focused())
                .and_then(|id| host.context().read_response(id));
            (pages.page, focus.map(|r| r.rect))
        };
        step(egui::Key::Tab);
        let display = step(egui::Key::ArrowDown).1.unwrap();
        let sound = step(egui::Key::ArrowDown).1.unwrap();
        assert!(sound.top() > display.top());
        assert_eq!(step(egui::Key::ArrowUp).1, Some(display));
        step(egui::Key::ArrowDown);
        let (page, card) = step(egui::Key::Enter);
        assert_eq!(page, Page::Sound);
        assert!(card.unwrap().left() > 184.);
        let (home, play) = step(egui::Key::Escape);
        assert_eq!(home, Page::Home);
        assert_eq!(play.unwrap().size(), vec2(180., 52.));
    }

    #[test]
    fn a_short_notice_spans_the_summary_at_both_sizes() {
        for (w, h, pad, y) in [(960, 600, 32, 270), (1280, 720, 48, 362)] {
            let mut host = crate::ui::UiHost::new();
            host.set_reference_height(h as f32);
            let mut pages = Pages::new(Install::here().unwrap(), host.context());
            pages.media.usable = true;
            pages.failure = Some(Failure::Crash);
            let mut frame = mercs_render::raster::Framebuffer::new(w, h);
            for _ in 0..2 {
                let (paint, _) = host.run((w, h), |ctx| pages.draw(ctx));
                frame.clear_transparent();
                paint.paint(&mut frame);
            }
            let edge = (y * w + w - pad) as usize;
            assert_ne!(frame.colour[edge - 4], FIELD.to_array());
            assert_eq!(frame.colour[edge + 4], FIELD.to_array());
        }
    }

    #[test]
    fn home_uses_a_fixed_rail_and_a_single_amber_primary_at_both_sizes() {
        let install = Install::here().unwrap();
        for (w, h, rail, x, y) in [(1280, 720, 232, 300, 260), (960, 600, 184, 235, 185)] {
            let pixels = render(&install, Vec::new(), w, h);
            assert_eq!(pixels.get_pixel(rail - 2, 1).0, RAISED.to_array());
            assert_eq!(pixels.get_pixel(x, y).0, AMBER.to_array());
            assert_eq!(pixels.get_pixel(w - 2, h - 2).0, FIELD.to_array());
        }
    }
}
