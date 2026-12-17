//! Match chat (ADR 0277). This state lives only as long as the match connection.

use std::collections::{BTreeSet, VecDeque};
use std::time::{Duration, Instant};

use mercs_net::msg::{
    ChatRelay, ChatScope, ChatSend, MAX_CHAT_BYTES, Presence, ScoreBoard, Slot, chat_character,
};
use winit::event::{ElementState, WindowEvent};
use winit::keyboard::{KeyCode, ModifiersState, PhysicalKey};

use crate::instrument::{Align, Canvas};

struct Line {
    at: Instant,
    author: String,
    scope: ChatScope,
    body: String,
}

#[derive(Default)]
pub(crate) struct Chat {
    history: VecDeque<Line>,
    draft: Option<ChatSend>,
    team_enabled: bool,
    // A key typed into the editor stays its own through repeats and release.
    captured: BTreeSet<PhysicalKey>,
    modifiers: ModifiersState,
    held: ModifiersState,
}

impl Chat {
    pub fn new(team_enabled: bool) -> Self {
        Self {
            team_enabled,
            ..Default::default()
        }
    }

    pub fn team_enabled(&self) -> bool {
        self.team_enabled
    }

    pub fn touch(&mut self, code: KeyCode, text: Option<&str>, send: impl FnOnce(ChatSend)) {
        let key = PhysicalKey::Code(code);
        // A soft key has no physical release. Preserve any real key held
        // across a tap so its repeat and release still belong to chat.
        let held = self.captured.contains(&key);
        self.press(key, text, false, Some(ChatScope::All), send);
        if !held {
            self.captured.remove(&key);
        }
    }

    pub fn typing(&self) -> bool {
        self.draft.is_some()
    }

    pub fn receive(
        &mut self,
        now: Instant,
        line: ChatRelay,
        me: Slot,
        scores: Option<&ScoreBoard>,
    ) {
        let body = line.text.trim();
        if body.is_empty() || !body.chars().all(chat_character) {
            return;
        }
        // Resolve now, before a newcomer can take the same seat.
        let own = line.from == me;
        let name = scores
            .and_then(|board| {
                board
                    .players
                    .iter()
                    .find(|p| p.slot == line.from && p.presence != Presence::Left)
            })
            .map(|p| p.name.trim())
            .filter(|s| !s.is_empty() && s.chars().all(chat_character));
        let who = if own {
            "You".to_owned()
        } else {
            format!("#{} {}", line.from, name.unwrap_or("Pilot"))
        };
        let author = match line.scope {
            ChatScope::All => format!("[ALL] {who}"),
            ChatScope::Team => format!("[TEAM] {who}"),
        };
        if self.history.len() == 8 {
            self.history.pop_front();
        }
        self.history.push_back(Line {
            at: now,
            author,
            scope: line.scope,
            body: body.to_owned(),
        });
    }

    /// Consume keyboard and pointer events while typing, but let focus,
    /// window management, and the live network clock continue.
    pub fn event(
        &mut self,
        event: &WindowEvent,
        open: Option<ChatScope>,
        send: impl FnOnce(ChatSend),
    ) -> bool {
        match event {
            WindowEvent::Focused(false) => {
                self.draft = None;
                self.captured.clear();
                self.modifiers = ModifiersState::empty();
                self.held = ModifiersState::empty();
                false
            }
            WindowEvent::KeyboardInput {
                event,
                is_synthetic,
                ..
            } => {
                let key = event.physical_key;
                if event.state == ElementState::Released {
                    return self.captured.remove(&key) || self.typing();
                }
                if *is_synthetic {
                    return self.typing();
                }
                self.press(key, event.text.as_deref(), event.repeat, open, send)
            }
            WindowEvent::ModifiersChanged(m) if self.typing() => {
                self.held = m.state();
                self.modifiers = m.state();
                true
            }
            WindowEvent::MouseInput { .. }
            | WindowEvent::MouseWheel { .. }
            | WindowEvent::Touch(_)
            | WindowEvent::CursorMoved { .. } => self.typing(),
            _ => false,
        }
    }

    fn press(
        &mut self,
        key: PhysicalKey,
        text: Option<&str>,
        repeat: bool,
        open: Option<ChatScope>,
        send: impl FnOnce(ChatSend),
    ) -> bool {
        if repeat && self.captured.contains(&key) && !self.typing() {
            return true;
        }
        if !repeat {
            self.captured.remove(&key);
        }
        let enter = matches!(
            key,
            PhysicalKey::Code(KeyCode::Enter | KeyCode::NumpadEnter)
        );
        if !self.typing() {
            let Some(scope) = open.filter(|_| enter && !repeat) else {
                return false;
            };
            self.modifiers = self.held;
            self.draft = Some(ChatSend {
                scope: if self.team_enabled {
                    scope
                } else {
                    ChatScope::All
                },
                text: String::new(),
            });
        } else if let Some(line) = self.edit(key, text, repeat) {
            send(line);
        }
        self.captured.insert(key);
        true
    }

    pub fn flight_modifiers(&mut self, held: ModifiersState) -> ModifiersState {
        self.held = held;
        self.modifiers &= held;
        held - self.modifiers
    }

    fn edit(&mut self, key: PhysicalKey, text: Option<&str>, repeat: bool) -> Option<ChatSend> {
        let draft = self.draft.as_mut()?;
        match key {
            PhysicalKey::Code(KeyCode::Escape) => self.draft = None,
            PhysicalKey::Code(KeyCode::Enter | KeyCode::NumpadEnter) => {
                if !repeat {
                    let mut line = self.draft.take()?;
                    line.text = line.text.trim().to_owned();
                    return (!line.text.is_empty()).then_some(line);
                }
            }
            PhysicalKey::Code(KeyCode::Tab) => {
                if !repeat && self.team_enabled {
                    draft.scope = match draft.scope {
                        ChatScope::All => ChatScope::Team,
                        ChatScope::Team => ChatScope::All,
                    };
                }
            }
            PhysicalKey::Code(KeyCode::Backspace) => {
                draft.text.pop();
            }
            _ => {
                for c in text
                    .unwrap_or_default()
                    .chars()
                    .filter(|&c| chat_character(c))
                {
                    if draft.text.len() + c.len_utf8() > MAX_CHAT_BYTES {
                        break;
                    }
                    draft.text.push(c);
                }
            }
        }
        None
    }
}

impl Chat {
    fn visible(&self, now: Instant) -> impl DoubleEndedIterator<Item = &Line> {
        self.history.iter().filter(move |l| {
            self.typing() || now.saturating_duration_since(l.at) < Duration::from_secs(12)
        })
    }

    // Measure in the actual HUD face. Wrap on words, falling back to a
    // character boundary for a continuous string. Keep the newest lines.
    pub fn paint(&self, c: &mut Canvas<'_>, now: Instant) {
        self.paint_panel(c, now, false);
    }

    pub fn paint_headset(&self, c: &mut Canvas<'_>, now: Instant) {
        self.paint_panel(c, now, true);
    }

    fn paint_panel(&self, c: &mut Canvas<'_>, now: Instant, headset: bool) {
        let (w, h) = (c.size.0 as f32, c.size.1 as f32);
        if w < 24.0 || h < 24.0 {
            return;
        }
        let px = if headset {
            30.
        } else {
            (h / 62.0).clamp(12.0, 36.0).min(w / 46.0)
        };
        let step = px * 1.25;
        let touch = !headset && crate::ui::touch::touch_shell();
        let width = if headset {
            w * 0.68
        } else {
            (px * 26.0).min(w * if touch && !self.typing() { 0.26 } else { 0.43 })
        };
        let pad = px * 0.6;
        let left = if headset {
            (w - width) * 0.5
        } else {
            w - width - if touch { w * 0.055 } else { pad }
        };
        // Reserve the upper target and lower instrument zones, even when
        // history grows while typing. VR paints onto its own logical canvas.
        let available = (h * if touch { 0.16 } else { 0.28 } - pad * 2.0).max(step * 3.0);
        let x = left + pad;
        let room = width - pad * 2.0;
        let mut rows = Vec::new();
        let max_rows = ((available / step).floor() as usize)
            .saturating_sub(if self.typing() { 2 } else { 0 })
            .clamp(1, if self.typing() { 6 } else { 4 });
        for line in self.visible(now).rev() {
            let mut body = line.body.as_str();
            let start = rows.len();
            while !body.is_empty() {
                let first = rows.len() == start;
                let author = if first { line.author.as_str() } else { "" };
                let offset = if first {
                    (c.atlas.width(px, author) + pad).min(room * 0.66)
                } else {
                    0.0
                };
                let mut end = body.len();
                if c.atlas.width(px, body) > room - offset {
                    let mut last_space = None;
                    let mut advance = 0.0;
                    for (i, ch) in body.char_indices() {
                        advance += c.atlas.width(px, ch.encode_utf8(&mut [0; 4]));
                        if ch == ' ' && i > 0 {
                            last_space = Some(i);
                        }
                        if advance > room - offset {
                            end = last_space.unwrap_or(i);
                            break;
                        }
                    }
                }
                if !first && end == 0 {
                    break;
                }
                rows.push((author, line.scope, offset, &body[..end]));
                body = body[end..].trim_start();
            }
            rows[start..].reverse();
            if rows.len() >= max_rows {
                // Never show a fragment without its sender.
                if start == 0 {
                    rows.drain(0..rows.len() - max_rows);
                } else if rows.len() > max_rows {
                    rows.truncate(start);
                }
                break;
            }
        }
        if rows.is_empty() && !self.typing() {
            return;
        }
        let count = rows.len() + usize::from(self.typing()) * 2;
        // Above the compass. Keep the last row clear of the instrument
        // tables, including when the editor expands to show recent history.
        let top = if headset {
            (h * 0.5 - 432. - step * count as f32 - pad).round()
        } else if touch {
            h * 0.04
        } else {
            ((h - step * count as f32 - pad) * 0.5).round()
        };
        let bottom = top + step * count as f32 + pad;
        let green = crate::enhanced_hud::GREEN;
        let white = [255, 255, 255, 255];
        let ink = |scope| match scope {
            ChatScope::All => white,
            ChatScope::Team => green,
        };
        c.fill_rect(
            [left, top, left + width, bottom],
            px * 0.22,
            [4, 15, 7, 215],
        );
        c.fill_rect(
            [left, top, left + width, top + (px * 0.09).max(1.0)],
            0.0,
            green,
        );
        c.push_clip([left, top, left + width, bottom]);
        let mut y = top + px * 1.2;
        for (author, scope, offset, body) in rows.into_iter().rev() {
            if !author.is_empty() {
                let mut shown = author;
                while !shown.is_empty() && c.atlas.width(px, shown) > offset - pad {
                    shown = &shown[..shown.char_indices().next_back().unwrap().0];
                }
                c.text([x, y], px, shown, ink(scope), Align::Left);
            }
            c.text([x + offset, y], px, body, ink(scope), Align::Left);
            y += step;
        }
        if let Some(draft) = &self.draft {
            let label = match draft.scope {
                ChatScope::All => "ALL",
                ChatScope::Team => "TEAM",
            };
            let offset = c.text([x, y], px, label, ink(draft.scope), Align::Left) + pad;
            let mut tail = draft.text.as_str();
            let mut advance = 0.0;
            for (i, ch) in tail.char_indices().rev() {
                advance += c.atlas.width(px, ch.encode_utf8(&mut [0; 4]));
                if advance > room - offset - pad {
                    tail = &tail[i + ch.len_utf8()..];
                    break;
                }
            }
            let cursor =
                x + offset + c.text([x + offset, y], px, tail, ink(draft.scope), Align::Left);
            c.fill_rect(
                [
                    cursor + 1.0,
                    y - px * 0.78,
                    cursor + px * 0.12 + 1.0,
                    y + px * 0.14,
                ],
                0.0,
                green,
            );
            y += step;
            let small = px * 0.74;
            c.text(
                [x, y],
                small,
                if self.team_enabled {
                    "Tab  All/Team   Enter  Send   Esc"
                } else {
                    "Enter  Send    Esc  Cancel"
                },
                green,
                Align::Left,
            );
            let bytes = format!("{} / {MAX_CHAT_BYTES}", draft.text.len());
            c.text(
                [x + room, y],
                small,
                &bytes,
                if draft.text.len() == MAX_CHAT_BYTES {
                    green
                } else {
                    white
                },
                Align::Right,
            );
        }
        c.pop_clip();
    }
}

pub(crate) fn visible(client: &crate::Client, now: Instant) -> Option<&Chat> {
    if client.menu_open {
        return None;
    }
    let chat = client.net.as_ref().and_then(|n| n.chat.as_ref());
    #[cfg(test)]
    let chat = chat.or(client.review_chat.as_ref());
    let chat = chat?;
    (chat.typing() || chat.visible(now).next().is_some()).then_some(chat)
}
#[cfg(test)]
mod tests {
    use mercs_app::controller::PlayerController;
    use mercs_net::identity::Identity;
    use mercs_net::msg::{
        ChatRelay, ChatScope, ChatSend, ClientHello, ClientReady, ClientReliable, HandshakeTerms,
        PROTOCOL_VERSION, ServerReliable,
    };
    use mercs_net::transport::{Client, NetEvent};
    use mercs_server::host::{self, CoopMatch, HostConfig};
    use std::time::{Duration, Instant};

    #[test]
    fn match_chat_owns_keys_through_release_and_keeps_recent_lines() {
        use mercs_net::msg::{MAX_CHAT_BYTES, Presence, ScoreBoard, ScoreLine};
        use winit::keyboard::{KeyCode::*, PhysicalKey::Code};
        let mut chat = super::Chat::new(true);
        let mut sent = vec![];
        let mut key = |k, t: Option<&str>, repeat, open| {
            chat.press(Code(k), t, repeat, open, |line| sent.push(line))
        };
        assert!(!key(Enter, None, false, None));
        assert!(key(Enter, None, false, Some(ChatScope::Team)));
        assert!(key(Enter, None, true, None));
        assert!(key(KeyW, Some(&"\u{e9}".repeat(105)), false, None));
        assert!(key(Tab, None, false, None));
        assert!(key(Tab, None, true, None));
        assert!(key(Tab, None, false, None));
        assert!(key(Backspace, None, false, None));
        assert!(key(Space, Some("a\n\u{202e}b"), false, None));
        assert!(key(NumpadEnter, None, false, None));
        assert!(key(KeyW, Some("w"), true, None));
        assert!(key(Enter, None, false, Some(ChatScope::All)));
        assert!(key(Escape, None, false, None));
        assert!(key(Escape, None, true, None));
        assert!(!key(KeyW, Some("w"), false, None));
        assert!(!chat.typing());
        let mut solo = super::Chat::default();
        solo.press(
            Code(Enter),
            None,
            false,
            Some(ChatScope::Team),
            |_| panic!(),
        );
        solo.press(Code(Tab), None, false, None, |_| panic!());
        assert_eq!(solo.draft.unwrap().scope, ChatScope::All);
        assert_eq!(sent.len(), 1);
        assert_eq!(sent[0].scope, ChatScope::Team);
        assert_eq!(sent[0].text.len(), MAX_CHAT_BYTES);
        assert!(sent[0].text.ends_with("ab"));

        let now = Instant::now();
        let board = ScoreBoard {
            leader: None,
            players: vec![ScoreLine {
                slot: 1,
                name: "Raven".into(),
                score: 0,
                kills: 0,
                presence: Presence::Here,
            }],
        };
        for _ in 0..10 {
            chat.receive(
                now,
                ChatRelay {
                    from: 1,
                    scope: ChatScope::All,
                    text: "Form on me.".into(),
                },
                0,
                Some(&board),
            );
        }
        assert_eq!(chat.visible(now).count(), 8);
        assert_eq!(chat.history[0].author, "[ALL] #1 Raven");
        let later = now + Duration::from_secs(13);
        assert_eq!(chat.visible(later).count(), 0);
        let mut atlas = crate::instrument::GlyphAtlas::new();
        let mut c = super::Canvas::new((640, 480), &mut atlas);
        chat.paint(&mut c, later);
        assert!(c.instances.is_empty());
        chat.press(Code(Enter), None, false, Some(ChatScope::All), |_| panic!());
        chat.paint(&mut c, later);
        assert!(!c.instances.is_empty());
        chat.event(
            &winit::event::WindowEvent::Focused(false),
            None,
            |_| panic!(),
        );
        assert!(!chat.typing());
    }

    #[test]
    fn chat_accents_use_the_hud_green_in_both_channels() {
        use winit::keyboard::{KeyCode, PhysicalKey};
        let mut atlas = crate::instrument::GlyphAtlas::new();
        for scope in [ChatScope::All, ChatScope::Team] {
            let mut chat = super::Chat::new(true);
            chat.press(
                PhysicalKey::Code(KeyCode::Enter),
                None,
                false,
                Some(scope),
                |_| panic!(),
            );
            let now = Instant::now();
            for (scope, text) in [
                (ChatScope::All, "Good luck, pilots."),
                (ChatScope::Team, "Meet at the ridge."),
            ] {
                chat.receive(
                    now,
                    ChatRelay {
                        from: 1,
                        scope,
                        text: text.into(),
                    },
                    0,
                    None,
                );
            }
            chat.draft.as_mut().unwrap().text = "On my way".into();
            let mut canvas = super::Canvas::new((1280, 720), &mut atlas);
            chat.paint(&mut canvas, now);
            let green = crate::enhanced_hud::GREEN;
            assert!(canvas.instances.iter().any(|i| i.colour == green));
            assert!(canvas.instances.iter().any(|i| i.colour == [255; 4]));
            assert!(canvas.instances.iter().all(|i| i.quad[0] > 640.0));
            // Optional review image over an actual flight frame. The fixture
            // uses invented lines only and never records live chat.
            if let (Some(source), Some(folder)) = (
                std::env::var_os("MERCS_CHAT_REVIEW_FRAME"),
                std::env::var_os("MERCS_RENDER_OUT"),
            ) {
                let image = image::open(source).unwrap().into_rgba8();
                assert_eq!(image.dimensions(), canvas.size);
                let mut pixels: Vec<_> = image.pixels().map(|p| p.0).collect();
                crate::instrument::rasterise(
                    &canvas.instances,
                    &canvas.atlas.texels,
                    &canvas.panels,
                    &mut pixels,
                    canvas.size.0,
                );
                let path = std::path::PathBuf::from(folder).join(format!("chat-{scope:?}.png"));
                std::fs::write(
                    path,
                    mercs_render::png::encode_rgba(canvas.size.0, canvas.size.1, &pixels),
                )
                .unwrap();
            }
            assert!(
                canvas
                    .instances
                    .iter()
                    .all(|i| { i.colour[3] < 255 || i.colour == green || i.colour == [255; 4] })
            );
        }
    }

    fn next(client: &Client, want: impl Fn(&ServerReliable) -> bool) -> ServerReliable {
        let until = Instant::now() + Duration::from_secs(5);
        while Instant::now() < until {
            if let Some(NetEvent::Reliable { bytes, .. }) = client.wait(Duration::from_millis(50))
                && !bytes.is_empty()
            {
                let message = ServerReliable::decode(&bytes).unwrap();
                if want(&message) {
                    return message;
                }
            }
        }
        panic!("No matching reply from the loopback host");
    }

    /// Same real match host, signing keys and ordered streams in both modes.
    /// Reverse key order under co-op to distinguish seats from join order.
    #[test]
    fn match_chat_over_loopback() {
        for (coop, team) in [(false, false), (false, true), (true, false)] {
            exercise_chat(coop, team, [0; 32], [1; 32]);
        }
    }

    #[test]
    #[ignore = "requires two isolated local archives"]
    fn review_match_archive_separation() {
        let archive = |key: &str| {
            mercs_net::identity::sha256(&std::fs::read(std::env::var_os(key).unwrap()).unwrap())
        };
        let local = archive("MERCS_PRJ");
        let other = archive("MERCS_REVIEW_OTHER_PRJ");
        assert_ne!(local, other);
        exercise_chat(false, true, local, other);
    }

    fn exercise_chat(coop: bool, team: bool, prj_hash: [u8; 32], other: [u8; 32]) {
        {
            let keys = [Identity::generate().unwrap(), Identity::generate().unwrap()];
            let terms = HandshakeTerms {
                build: host::BUILD.into(),
                prj_hash,
                mwm_hash: [0; 32],
                packages: vec![],
            };
            let mut config = HostConfig::new(([127, 0, 0, 1], 0).into(), terms);
            config.coop = coop.then(|| CoopMatch {
                keys: keys.iter().rev().map(Identity::public_key).collect(),
                order_slots: vec![(1, 1)],
            });
            let mut runtime = crate::net_puppet::tests::copy();
            let mut wing = runtime.pilots[0].clone();
            wing.actor_index = Some(1);
            wing.mech = runtime.ai.remove(0).mech;
            // Authored lance mates may have their own mission group.
            runtime.match_options.team_game = team;
            wing.group = if team { runtime.pilots[0].group } else { 1 };
            runtime.pilots.push(wing);
            let session = mercs_session::Session::new(runtime, PlayerController::new(90.0));
            let host = host::start(config, session).unwrap();
            if !coop {
                let key = Identity::generate().unwrap();
                let client = Client::connect(
                    host.local_addr(),
                    Some(host.fingerprint()),
                    Default::default(),
                )
                .unwrap();
                client.send_reliable(
                    ClientReliable::Hello(Box::new(ClientHello {
                        protocol: PROTOCOL_VERSION,
                        build: host::BUILD.into(),
                        addons: [0; 32],
                        prj_hash: other,
                        display_name: "Mismatch".into(),
                        mech: String::new(),
                        public_key: key.public_key(),
                        proof: key.prove(&client.keying_material()),
                        password: [0; 32],
                        design: None,
                    }))
                    .encode(),
                );
                let refused = next(&client, |m| {
                    matches!(m, ServerReliable::Refusal(_) | ServerReliable::Welcome(_))
                });
                assert!(
                    matches!(refused,ServerReliable::Refusal(r) if r.reason==mercs_net::msg::RefuseReason::Archive)
                );
                println!("Mismatched PRJ refused before admission");
            }
            let mut loading = coop;
            let ready = |client: &Client| {
                client.send_reliable(
                    ClientReliable::Ready(ClientReady {
                        mwm_hash: [0; 32],
                        packages: vec![],
                    })
                    .encode(),
                );
                next(client, |m| matches!(m, ServerReliable::Scores(_)));
            };
            let mut participants = Vec::from(keys);
            if !coop {
                participants.push(Identity::generate().unwrap());
            }
            let clients: Vec<_> = participants
                .into_iter()
                .map(|key| {
                    let client = Client::connect(
                        host.local_addr(),
                        Some(host.fingerprint()),
                        Default::default(),
                    )
                    .unwrap();
                    client.send_reliable(
                        ClientReliable::Hello(Box::new(ClientHello {
                            protocol: PROTOCOL_VERSION,
                            build: host::BUILD.into(),
                            addons: [0; 32],
                            prj_hash,
                            display_name: mercs_net::identity::hex(&key.public_key())[..8]
                                .to_owned(),
                            mech: String::new(),
                            public_key: key.public_key(),
                            proof: key.prove(&client.keying_material()),
                            password: [0; 32],
                            design: None,
                        }))
                        .encode(),
                    );
                    next(&client, |m| matches!(m, ServerReliable::Welcome(_)));
                    if loading {
                        loading = false;
                    } else {
                        ready(&client);
                    }
                    client
                })
                .collect();
            if coop {
                // Guest connected first but still loading. A reliable echo
                // on the commander stream establishes ordering without sleeps.
                for command in [2, 3] {
                    clients[1].send_reliable(
                        ClientReliable::Order {
                            tick: 0,
                            order: mercs_net::msg::Order::IssueOrder {
                                addressee: 1,
                                command,
                            },
                        }
                        .encode(),
                    );
                }
                clients[1].send_reliable(
                    ClientReliable::Chat(ChatSend {
                        scope: ChatScope::All,
                        text: "loaded?".into(),
                    })
                    .encode(),
                );
                next(&clients[1], |m| matches!(m, ServerReliable::Chat(_)));
                ready(&clients[0]);
                let seen = next(&clients[0], |m| matches!(m, ServerReliable::LanceOrder(_)));
                assert!(matches!(seen,ServerReliable::LanceOrder(o) if o.command==3 && o.from==0));
            }
            let say = |scope, text: &str| {
                clients[0].send_reliable(
                    ClientReliable::Chat(ChatSend {
                        scope,
                        text: text.into(),
                    })
                    .encode(),
                )
            };
            say(ChatScope::All, "bad\nline");
            say(ChatScope::Team, "team");
            say(ChatScope::All, " all ");
            for (i, client) in clients.iter().enumerate() {
                let hear = |scope, text: &str| {
                    let message = next(client, |m| matches!(m, ServerReliable::Chat(_)));
                    assert_eq!(
                        message,
                        ServerReliable::Chat(ChatRelay {
                            from: u8::from(coop),
                            scope,
                            text: text.into()
                        })
                    );
                };
                if coop || (team && i < 2) {
                    hear(ChatScope::Team, "team");
                }
                hear(ChatScope::All, "all");
            }
            // A subsequent public line is an ordered fence on every
            // stream, including the watcher's. No team relay may precede it.
            let mut editor = super::Chat::new(coop || team);
            use winit::keyboard::{KeyCode::*, PhysicalKey::Code};
            for (code, text) in [(Enter, None), (KeyR, Some("reply")), (NumpadEnter, None)] {
                assert!(
                    editor.press(Code(code), text, false, Some(ChatScope::All), |line| {
                        clients[1].send_reliable(ClientReliable::Chat(line).encode())
                    })
                );
            }
            for client in &clients {
                assert_eq!(
                    next(client, |m| matches!(m, ServerReliable::Chat(_))),
                    ServerReliable::Chat(ChatRelay {
                        from: u8::from(!coop),
                        scope: ChatScope::All,
                        text: "reply".into()
                    })
                );
            }
            println!(
                "Chat echoed both ways, co-op = {coop}, team = {team}, peers = {}",
                clients.len()
            );
            host.join();
        }
    }
}
