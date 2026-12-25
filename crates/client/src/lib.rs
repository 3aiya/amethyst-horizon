//! Amethyst Client, the Fabric mod (<https://github.com/3aiya/amethyst-client>), for Horizon and
//! built into the game: HUD modules, macros, the styled scoreboard, chat tweaks and automatic login
//! on the Amethyst servers. Right Shift opens its menu.
//!
//! What the mod API can't do is in the engine (`patches/`), switched through [`amethyst_bridge`]:
//! answering a server's login dialog and keeping its resource packs loaded. The launcher does the
//! mod's accounts, Discord presence and pinned server for Horizon.

mod config;
mod draw;
mod hud;
mod macros;
mod menu;
mod modules;
mod sidebar;

use amethyst_bridge::login::{self, Answer};
use config::Config;
use mod_api::text::{TextContent, TextStyle};
use mod_api::{
    ClientChatReceivedEvent, ClientHost, ClientTickPreEvent, ConfigPath, Flow, GuiLayerPreEvent,
    Hooks, InputKeyEvent, KeyAction, KeyRegistration, Registrar, RegistrationContext,
    RenderGuiPostEvent, ScreenCharTypedPreEvent, ScreenKeyPressedPreEvent,
    ScreenMouseButtonPressedPreEvent, ScreenMouseButtonReleasedPreEvent,
    ScreenMouseDraggedPreEvent, ScreenMouseScrolledPreEvent, ScreenRenderPostEvent, Text,
};
use modules::{MODULES, index};
use regex::Regex;
use std::sync::{LazyLock, Mutex, MutexGuard, PoisonError};

pub const MOD_ID: &str = "amethyst_client";
/// The manifest the game reads, as this mod has no package on disk.
pub const MANIFEST_TOML: &str = include_str!("../horizon-mod.toml");
pub const BUILT: mod_api::__private::native::BuiltMod = mod_api::__private::native::BuiltMod {
    id: MOD_ID,
    version: env!("CARGO_PKG_VERSION"),
    side: mod_api::Side::Client,
};

pub fn entry() -> mod_api::ModEntry {
    mod_api::ModEntry::new(MOD_ID, Box::new(AmethystClient))
}

const KEY_MENU: &str = "menu";
/// In the mod's own folder.
const FILE: &str = "client.json";

#[derive(Default)]
struct State {
    config: Config,
    loaded: bool,
    /// A choice changed and isn't saved yet.
    changed: bool,
    in_world: bool,
    /// On one of the Amethyst servers.
    amethyst: bool,
    live: hud::Live,
    menu: menu::Menu,
    menu_open: bool,
    queue: macros::Queue,
    /// Lines for the player's chat, and logins to send, on the next tick.
    tell: Vec<String>,
    logins: Vec<String>,
}

static STATE: LazyLock<Mutex<State>> = LazyLock::new(Mutex::default);

/// Never held over a call that changes the game: that could call one of this mod's hooks.
fn state() -> MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(PoisonError::into_inner)
}

impl State {
    fn on(&self, id: &str) -> bool {
        self.config.on(index(id))
    }

    /// A key pressed in the game: its modules switch and its macros' lines wait to be sent.
    fn pressed(&mut self, key: &str) {
        for i in 0..MODULES.len() {
            if self.config.key(i) == key {
                self.config.toggle(i);
                self.changed = true;
            }
        }
        if self.on("macros") {
            for m in self.config.macros.iter().filter(|m| !m.off && m.key == key) {
                self.queue.add(m);
            }
        }
    }

    /// The macro line to send this tick.
    fn next_line(&mut self) -> Option<String> {
        if !self.on("macros") {
            self.queue.clear();
            return None;
        }
        let delay = self.config.value(index("macros"), "delay");
        self.queue.next(delay as u32)
    }
}

/// Vanilla's join and leave messages.
const JOIN_KEYS: [&str; 3] = [
    "multiplayer.player.joined",
    "multiplayer.player.joined.renamed",
    "multiplayer.player.left",
];
/// The usual plugins' formats: `[+] Name`, `» Name joined the server`, `Name has left`.
static JOINS: LazyLock<[Regex; 2]> = LazyLock::new(|| {
    [
        r"^\W{0,3}\s*[\[(]?\s*[+\-]\s*[\])]?\s*\w{3,16}\s*$",
        r"(?i)^\W{0,3}\s*(\[[^\]]{1,16}\]\s*)?\w{3,16}\s+(has\s+)?(joined|left|quit)(\s+the\s+(game|server|network|lobby|hub))?\s*[.!]?\s*$",
    ]
    .map(|p| Regex::new(p).expect("a valid pattern"))
});

fn joins_or_leaves(message: &Text) -> bool {
    if let TextContent::Translatable { key, .. } = &message.content
        && JOIN_KEYS.contains(&key.as_str())
    {
        return true;
    }
    let plain = message.plain();
    JOINS.iter().any(|p| p.is_match(plain.trim()))
}

fn load(host: &dyn ClientHost) {
    if state().loaded {
        return;
    }
    let read = ConfigPath::new(FILE).and_then(|path| host.data_files().read(&path));
    let mut s = state();
    s.loaded = true;
    if let Some(text) = read.ok().and_then(|b| String::from_utf8(b).ok()) {
        s.config = Config::read(&text);
    }
}

fn save(host: &dyn ClientHost, text: &str) {
    let path = ConfigPath::new(FILE);
    if let Err(e) = path.and_then(|path| host.data_files().write(&path, text.as_bytes())) {
        log::warn!("Amethyst Client: the settings weren't saved: {e:?}");
    }
}

#[derive(Default)]
struct AmethystClient;

#[mod_api::horizon_mod]
impl Hooks for AmethystClient {
    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        r.register_key_mapping(
            KeyRegistration::new(KEY_MENU, "key.keyboard.right.shift")
                .label("amethyst_client.key.menu")
                .category("amethyst_client.key.category"),
        );
    }

    fn client_tick_pre(&self, host: &mut dyn ClientHost, _: &mut ClientTickPreEvent) {
        load(&*host);
        let on = host.on(MOD_ID);
        let clicked = host.consume_click(MOD_ID, KEY_MENU);
        let menu_open = host.mod_screen() == Some(MOD_ID);
        let me = host.local_player();
        let position = me.and_then(|p| p.entity().position(&*host));
        let playing = host.playing();
        let server = host.client_session().client_server();
        let address = server
            .filter(|s| !s.integrated_local)
            .and_then(|s| s.address);

        let mut guard = state();
        let s = &mut *guard;
        amethyst_bridge::set_keep_packs(on && s.on("keep_packs"));
        amethyst_bridge::set_auto_login(on && s.on("auto_login"));
        s.amethyst = address.is_some_and(|a| amethyst_bridge::is_amethyst_server(&a));
        let was_in_world = std::mem::replace(&mut s.in_world, position.is_some());
        if s.in_world != was_in_world {
            s.queue.clear();
            s.live.join();
        }
        let mut send = None;
        if let (true, Some(at)) = (on, position) {
            let vertical = s.config.flag(index("speed"), "axes");
            s.live.moved(at, vertical);
            send = s.next_line();
        }
        // A login goes before a macro, whose line then waits for the next tick.
        if s.in_world
            && let Some(login) = s.logins.pop()
        {
            if let Some(line) = send.replace(login) {
                s.queue.put_back(line);
            }
        }
        s.menu_open = menu_open;
        // Saved once the menu closes, not at each step of a slider.
        let changed = (s.changed && !menu_open).then(|| s.config.write());
        if changed.is_some() {
            s.changed = false;
        }
        let open = on && clicked && playing && s.in_world;
        if open {
            s.menu.opened();
        }
        let tell = if s.in_world {
            std::mem::take(&mut s.tell)
        } else {
            Vec::new()
        };
        drop(guard);

        if let Some(text) = changed {
            save(&*host, &text);
        }
        if open && !host.mod_screen_open(MOD_ID) {
            log::debug!("Amethyst Client: the menu can't open over what is open");
        }
        for line in tell {
            let _ = host.chat_line(Text::literal(format!("§d[Amethyst Client] §f{line}")));
        }
        if let Some(line) = send
            && let Err(e) = host.send_chat(&line)
        {
            // Never the line itself: it may be a login.
            log::warn!("Amethyst Client: a message wasn't sent: {e}");
        }
    }

    fn input_key(&self, host: &mut dyn ClientHost, event: &mut InputKeyEvent<'_>) {
        // In the game only: a key in a screen (chat, an inventory, the menu) is that screen's.
        if event.action == KeyAction::Press && host.playing() && host.on(MOD_ID) {
            state().pressed(event.key);
        }
    }

    fn client_chat_received(
        &self,
        host: &mut dyn ClientHost,
        event: &mut ClientChatReceivedEvent<'_>,
    ) -> Flow {
        if !host.on(MOD_ID) || event.overlay {
            return Flow::Continue;
        }
        let mut s = state();
        if event.system
            && s.amethyst
            && s.on("auto_login")
            && let Some(kind) = login::chat_kind(&event.message.plain())
        {
            match login::asked(kind, false) {
                Answer::Send(password) => s.logins.push(match kind {
                    login::Kind::Login => format!("/login {password}"),
                    login::Kind::Register => format!("/register {password} {password}"),
                }),
                Answer::Tell(line) => s.tell.push(line.to_owned()),
                Answer::Nothing => {}
            }
        }
        if event.system && s.on("hide_join_leave") && joins_or_leaves(event.message) {
            return Flow::Cancel;
        }
        let i = index("chat_timestamps");
        if s.config.on(i) {
            let time = hud::clock(!s.config.flag(i, "24h"), s.config.flag(i, "seconds"));
            let mut grey = TextStyle::default();
            grey.color = Some("gray".to_owned());
            let message = std::mem::replace(event.message, Text::literal(""));
            *event.message = Text::literal("")
                .append(Text::literal(format!("[{time}] ")).with_style(grey))
                .append(message);
        }
        Flow::Continue
    }

    fn gui_layer_pre(&self, host: &dyn ClientHost, event: &mut GuiLayerPreEvent<'_>) -> Flow {
        let layer = event.layer.strip_prefix("minecraft:");
        let layer = layer.unwrap_or(event.layer);
        let hides = match layer {
            "boss_overlay" => "hide_boss_bar",
            "title" => "hide_titles",
            "scoreboard_sidebar" => "hide_scoreboard",
            _ => return Flow::Continue,
        };
        if !host.on(MOD_ID) {
            return Flow::Continue;
        }
        let style = {
            let s = state();
            if s.on(hides) {
                return Flow::Cancel;
            }
            let (i, c) = (index("styled_scoreboard"), &s.config);
            let here = s.amethyst || c.flag(i, "everywhere");
            if layer != "scoreboard_sidebar" || !c.on(i) || !here {
                return Flow::Continue;
            }
            sidebar::Style {
                left: c.value(i, "side") != 0.0,
                title: c.flag(i, "title"),
                footer: c.flag(i, "footer"),
                background: c.value(i, "background"),
            }
        };
        let Some(lines) = host.client_session().client_sidebar() else {
            return Flow::Continue;
        };
        sidebar::draw(host, &mut *event.draw, lines, &style);
        Flow::Cancel
    }

    fn render_gui_post(&self, host: &dyn ClientHost, event: &mut RenderGuiPostEvent<'_>) {
        if !host.on(MOD_ID) || host.debug_overlay_visible() {
            return;
        }
        let mut guard = state();
        let s = &mut *guard;
        // The menu covers the screen, and draws the modules itself while they're moved.
        if s.in_world && !s.menu_open {
            let draw = &mut *event.draw;
            hud::draw(&s.config, &mut s.live, host, draw, s.amethyst, false);
        }
    }

    fn screen_render_post(&self, host: &dyn ClientHost, event: &mut ScreenRenderPostEvent<'_>) {
        if host.mod_screen() != Some(MOD_ID) {
            return;
        }
        let mut guard = state();
        let s = &mut *guard;
        s.menu_open = true;
        let (draw, mouse) = (&mut *event.draw, event.screen.mouse);
        s.menu.draw(&s.config, &mut s.live, host, draw, mouse);
    }

    fn screen_mouse_button_pressed_pre(
        &self,
        host: &dyn ClientHost,
        event: &mut ScreenMouseButtonPressedPreEvent<'_>,
    ) -> Flow {
        on_menu(host, |s| {
            let mouse = event.screen.mouse;
            s.menu.press(&mut s.config, mouse, event.button)
        })
    }

    fn screen_mouse_dragged_pre(
        &self,
        host: &dyn ClientHost,
        event: &mut ScreenMouseDraggedPreEvent<'_>,
    ) -> Flow {
        let [_, _, w, h] = event.screen.rect;
        on_menu(host, |s| {
            let hud = [w, h].map(|v| (v / s.config.scale as f32) as i32);
            s.menu.dragged(&mut s.config, hud, event.screen.mouse)
        })
    }

    fn screen_mouse_button_released_pre(
        &self,
        host: &dyn ClientHost,
        _: &mut ScreenMouseButtonReleasedPreEvent<'_>,
    ) -> Flow {
        on_menu(host, |s| {
            s.menu.released();
            false
        })
    }

    fn screen_mouse_scrolled_pre(
        &self,
        host: &dyn ClientHost,
        event: &mut ScreenMouseScrolledPreEvent<'_>,
    ) -> Flow {
        on_menu(host, |s| {
            s.menu.scrolled(event.scroll[1]);
            false
        })
    }

    fn screen_key_pressed_pre(
        &self,
        host: &dyn ClientHost,
        event: &mut ScreenKeyPressedPreEvent<'_>,
    ) -> Flow {
        let mut used = false;
        on_menu(host, |s| {
            let changed;
            (used, changed) = s.menu.key(&mut s.config, event.key);
            changed
        });
        // Escape is the game's when the menu has no use for it: it closes the menu.
        if used { Flow::Cancel } else { Flow::Continue }
    }

    fn screen_char_typed_pre(
        &self,
        host: &dyn ClientHost,
        event: &mut ScreenCharTypedPreEvent<'_>,
    ) -> Flow {
        on_menu(host, |s| s.menu.typed(&mut s.config, event.c))
    }
}

/// Runs `act` when this mod's menu is the open screen; `act` says whether a choice changed.
fn on_menu(host: &dyn ClientHost, act: impl FnOnce(&mut State) -> bool) -> Flow {
    if host.mod_screen() != Some(MOD_ID) {
        return Flow::Continue;
    }
    let mut s = state();
    let changed = act(&mut s);
    s.changed |= changed;
    Flow::Cancel
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn join_and_leave_lines_are_told_from_chat() {
        for line in [
            "[+] Alex",
            "» Steve joined the server",
            "Notch has left",
            "Alex left the game.",
            "[VIP] Alex joined!",
        ] {
            assert!(joins_or_leaves(&Text::literal(line)), "{line}");
        }
        for line in [
            "Alex joined my clan yesterday",
            "- 5 coins",
            "Steve: Alex left",
            "You left the arena because you lost",
        ] {
            assert!(!joins_or_leaves(&Text::literal(line)), "{line}");
        }
        let vanilla = Text::translate("multiplayer.player.left", Vec::new());
        assert!(joins_or_leaves(&vanilla));
    }

    #[test]
    fn a_key_toggles_its_module_and_sends_its_macro() {
        let mut s = State::default();
        let fps = index("fps");
        s.config.edit(fps).key = "key.keyboard.g".into();
        s.config.macros.push(config::Macro {
            text: "/home".into(),
            key: "key.keyboard.g".into(),
            ..config::Macro::default()
        });
        s.pressed("key.keyboard.h");
        assert_eq!((s.config.on(fps), s.next_line()), (false, None));
        s.pressed("key.keyboard.g");
        assert_eq!((s.config.on(fps), s.changed), (true, true));
        assert_eq!(s.next_line(), Some("/home".into()));
        // With Macros off a key sends nothing, and what waited goes.
        s.pressed("key.keyboard.g");
        s.config.toggle(index("macros"));
        s.pressed("key.keyboard.g");
        assert_eq!(s.next_line(), None);
        s.config.toggle(index("macros"));
        assert_eq!(s.next_line(), None);
    }
}
