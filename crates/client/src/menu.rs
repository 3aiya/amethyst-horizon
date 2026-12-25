//! The menu (Right Shift): the modules by category with their settings, the macros, and dragging
//! the HUD. Every control is drawn with what a click on it does, so both always agree.

use crate::config::{Config, MAX_MACROS, Macro};
use crate::draw::{self, LINE, Pen, THEMES, with_alpha};
use crate::hud::{self, Live};
use crate::modules::{Category, Kind, MODULES};
use mod_api::{ClientHost, DrawContext};

const COLUMN: i32 = 118;
const COLUMN_GAP: i32 = 6;
const HEADER: i32 = 18;
const ROW: i32 = 15;
const FOOTER: i32 = 26;
const MACRO_ROW: i32 = 22;

const LEFT: i32 = 0;
const RIGHT: i32 = 1;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Page {
    #[default]
    Modules,
    Macros,
    Hud,
}

/// What a click on a part of the menu does.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Do {
    Toggle(usize),
    Set(usize, usize, f64),
    /// Holds a slider, on its track (left edge and width).
    Slide(Slider, [i32; 2]),
    Bind(Bind),
    Theme,
    Go(Page),
    AddMacro,
    DeleteMacro(usize),
    SwitchMacro(usize),
    /// Types into a macro's name (true) or text.
    Type(usize, bool),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Slider {
    Setting(usize, usize),
    Scale,
    Opacity,
}

/// What waits for a key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Bind {
    Module(usize),
    Macro(usize),
}

#[derive(Default)]
pub struct Menu {
    pub page: Page,
    /// The module whose settings show.
    open: Option<usize>,
    scroll: i32,
    max_scroll: i32,
    /// The last frame's parts, later ones on top.
    parts: Vec<([i32; 4], Do)>,
    slider: Option<(Slider, [i32; 2])>,
    bind: Option<Bind>,
    typing: Option<(usize, bool)>,
    /// The HUD's boxes, and the one dragged with where it's held.
    boxes: Vec<(usize, [i32; 4])>,
    drag: Option<(usize, [i32; 2])>,
    /// The last frame's scale.
    scale: f32,
}

fn inside([x, y, w, h]: [i32; 4], at: [i32; 2]) -> bool {
    at[0] >= x && at[0] < x + w && at[1] >= y && at[1] < y + h
}

/// `key.keyboard.left.shift` as `Left Shift`.
fn key_name(key: &str) -> String {
    let short = key
        .strip_prefix("key.keyboard.")
        .or_else(|| key.strip_prefix("key."))
        .unwrap_or(key);
    let capital = |word: &str| {
        let mut chars = word.chars();
        let first = chars.next().into_iter().flat_map(char::to_uppercase);
        first.chain(chars).collect::<String>()
    };
    short.split('.').map(capital).collect::<Vec<_>>().join(" ")
}

/// A binding as its button shows it.
fn binding(key: &str, waiting: bool, none: &str) -> String {
    if waiting {
        "...".to_owned()
    } else if key.is_empty() {
        none.to_owned()
    } else {
        key_name(key)
    }
}

impl Menu {
    pub fn opened(&mut self) {
        *self = Self {
            open: self.open,
            ..Self::default()
        };
    }

    fn at(&self, mouse: [f32; 2]) -> [i32; 2] {
        mouse.map(|m| (m / self.scale.max(0.01)).floor() as i32)
    }

    pub fn draw(
        &mut self,
        c: &Config,
        live: &mut Live,
        host: &dyn ClientHost,
        draw: &mut dyn DrawContext,
        mouse: [f32; 2],
    ) {
        self.parts.clear();
        self.boxes.clear();
        let [w, h] = draw.size();
        let columns = Category::ALL.len() as i32 * (COLUMN + COLUMN_GAP) + COLUMN_GAP;
        if self.page == Page::Hud {
            self.scale = c.scale as f32;
            self.boxes = hud::draw(c, live, host, draw, true, true);
        } else {
            self.scale = (w / columns as f32).min(1.0);
            draw.fill([0.0, 0.0, w, h], 0x9900_0000);
        }
        let at = self.at(mouse);
        let mut pen = Pen {
            draw,
            scale: self.scale,
            theme: &THEMES[c.theme],
            opacity: 1.0,
        };
        match self.page {
            Page::Modules => self.modules(&mut pen, c, at),
            Page::Macros => self.macros(&mut pen, c, at),
            Page::Hud => self.edit_hud(&mut pen, at),
        }
    }

    /// A button; without something to do it is greyed out.
    fn button(
        &mut self,
        pen: &mut Pen<'_>,
        rect: [i32; 4],
        text: &str,
        at: [i32; 2],
        act: Option<Do>,
    ) {
        let hover = act.is_some() && inside(rect, at);
        let theme = pen.theme;
        let (fill, border) = if hover {
            (theme.hover, theme.accent)
        } else {
            (theme.card, theme.border)
        };
        pen.panel(rect, 3, fill, border);
        let ink = if act.is_some() {
            draw::HEADLINE
        } else {
            draw::MUTED
        };
        let [x, y, w, h] = rect;
        let text = pen.clip(text, w - 6);
        pen.centred(&text, x + w / 2, y + (h - LINE) / 2 + 1, ink);
        self.parts.extend(act.map(|act| (rect, act)));
    }

    /// A slider's track along the bottom of `rect`, filled to `part` (0 to 1).
    fn track(&mut self, pen: &mut Pen<'_>, rect: [i32; 4], part: f64, slider: Slider) {
        let [x, y, w, h] = rect;
        let (accent, border) = (pen.theme.accent, pen.theme.border);
        let filled = (f64::from(w) * part.clamp(0.0, 1.0)).round() as i32;
        pen.fill([x, y + h - 3, w, 2], border);
        pen.fill([x, y + h - 3, filled, 2], accent);
        pen.fill([x + filled - 1, y + h - 5, 3, 6], draw::HEADLINE);
        self.parts.push((rect, Do::Slide(slider, [x, w])));
    }

    fn modules(&mut self, pen: &mut Pen<'_>, c: &Config, at: [i32; 2]) {
        let [w, h] = pen.size();
        let all = Category::ALL.len() as i32 * (COLUMN + COLUMN_GAP) - COLUMN_GAP;
        let left = (w - all) / 2;
        let view = h - FOOTER;
        let mut about = "Click a module to turn it on or off. Right-click it for its settings.";
        let mut lowest = 0;
        let theme = pen.theme;
        for (n, category) in Category::ALL.into_iter().enumerate() {
            let x = left + n as i32 * (COLUMN + COLUMN_GAP);
            let mut y = 8 - self.scroll;
            pen.panel([x, y, COLUMN, HEADER], 3, theme.sidebar, theme.border);
            pen.fill([x + 3, y, COLUMN - 6, 1], theme.accent);
            pen.centred(category.name(), x + COLUMN / 2, y + 5, draw::HEADLINE);
            y += HEADER + 1;
            for (i, m) in MODULES.iter().enumerate() {
                if m.category != category {
                    continue;
                }
                let rect = [x, y, COLUMN, ROW];
                let hover = inside(rect, at) && at[1] < view;
                let on = c.on(i);
                pen.fill(rect, if hover { theme.hover } else { theme.card });
                if on {
                    pen.fill([x, y, 2, ROW], theme.accent);
                }
                let ink = if on { theme.accent } else { draw::SOFT };
                pen.text(m.name, x + 6, y + 4, ink);
                let sign = if self.open == Some(i) { "-" } else { "+" };
                pen.text(sign, x + COLUMN - 10, y + 4, draw::MUTED);
                if hover {
                    about = m.about;
                }
                self.parts.push((rect, Do::Toggle(i)));
                y += ROW;
                if self.open == Some(i) {
                    y = self.settings(pen, c, i, [x, y], at);
                }
            }
            lowest = lowest.max(y + self.scroll);
        }
        self.max_scroll = (lowest + 8 - view).max(0);
        self.scroll = self.scroll.min(self.max_scroll);
        self.footer(pen, c, about, at);
    }

    /// Module `i`'s settings under its row; returns where they end.
    fn settings(
        &mut self,
        pen: &mut Pen<'_>,
        c: &Config,
        i: usize,
        [x, mut y]: [i32; 2],
        at: [i32; 2],
    ) -> i32 {
        let theme = pen.theme;
        let row = |pen: &mut Pen<'_>, y: i32, name: &str, value: &str, ink: u32| {
            let rect = [x, y, COLUMN, ROW];
            pen.fill(rect, theme.sidebar);
            let value = pen.clip(value, COLUMN - 40);
            let end = pen.width(&value);
            let name = pen.clip(name, COLUMN - end - 18);
            let hover = inside(rect, at);
            let label = if hover { draw::HEADLINE } else { draw::LABEL };
            pen.text(&name, x + 8, y + 3, label);
            pen.text(&value, x + COLUMN - 5 - end, y + 3, ink);
            rect
        };
        for (n, s) in MODULES[i].settings.iter().enumerate() {
            let value = c.value(i, s.key);
            let off = matches!(s.kind, Kind::Toggle(_)) && value == 0.0;
            let ink = if off { draw::MUTED } else { theme.accent };
            let rect = row(pen, y, s.name, &s.shown(value), ink);
            match s.kind {
                Kind::Toggle(_) => self.parts.push((rect, Do::Set(i, n, 1.0 - value))),
                Kind::Mode(options) => {
                    let next = (value as usize + 1) % options.len();
                    self.parts.push((rect, Do::Set(i, n, next as f64)));
                }
                Kind::Slider { min, max, .. } => {
                    let part = (value - min) / (max - min);
                    let track = [x + 8, y, COLUMN - 13, ROW];
                    self.track(pen, track, part, Slider::Setting(i, n));
                }
            }
            y += ROW;
        }
        let bind = Bind::Module(i);
        let key = binding(c.key(i), self.bind == Some(bind), "None");
        let rect = row(pen, y, "Key", &key, theme.accent);
        self.parts.push((rect, Do::Bind(bind)));
        y + ROW
    }

    fn footer(&mut self, pen: &mut Pen<'_>, c: &Config, about: &str, at: [i32; 2]) {
        let [w, h] = pen.size();
        let y = h - FOOTER;
        let theme = pen.theme;
        pen.fill([0, y, w, FOOTER], theme.sidebar);
        pen.fill([0, y, w, 1], theme.accent);
        // A row scrolled under the footer takes no clicks there.
        self.parts.retain(|([_, top, _, _], _)| *top < y);
        self.parts.iter_mut().for_each(|([_, top, _, height], _)| {
            *height = (*height).min(y - *top);
        });
        let mut x = 8;
        for (text, width, act) in [
            (format!("Theme: {}", theme.name), 84, Do::Theme),
            ("Move HUD".to_owned(), 66, Do::Go(Page::Hud)),
            ("Macros".to_owned(), 54, Do::Go(Page::Macros)),
        ] {
            self.button(pen, [x, y + 5, width, 17], &text, at, Some(act));
            x += width + 4;
        }
        for (name, value, part, slider) in [
            ("HUD scale", c.scale, (c.scale - 0.5) / 1.5, Slider::Scale),
            ("Background", c.opacity, c.opacity, Slider::Opacity),
        ] {
            let text = format!("{name} {:.0}%", value * 100.0);
            pen.text(&text, x + 4, y + 5, draw::LABEL);
            self.track(pen, [x + 4, y + 5, 92, 17], part, slider);
            x += 104;
        }
        let about = pen.clip(about, w - x - 12);
        let end = pen.width(&about);
        pen.text(&about, w - 8 - end, y + 9, draw::LABEL);
    }

    fn macros(&mut self, pen: &mut Pen<'_>, c: &Config, at: [i32; 2]) {
        const TOP: i32 = 38;
        let [w, h] = pen.size();
        let wide = (w - 16).min(560);
        let x = (w - wide) / 2;
        let end = x + wide;
        pen.text("Macros", x, 10, draw::HEADLINE);
        let hint = if self.bind.is_some() {
            "Press a key for the macro. Backspace clears it, Escape cancels."
        } else {
            "A line that starts with / is a command. Put ;; between lines to send several."
        };
        pen.text(hint, x, 22, draw::LABEL);
        let rows = ((h - TOP - FOOTER - 8) / MACRO_ROW).max(1);
        self.max_scroll = (c.macros.len() as i32 - rows).max(0);
        self.scroll = self.scroll.min(self.max_scroll);
        if c.macros.is_empty() {
            pen.text("No macros yet.", x, TOP + 4, draw::MUTED);
        }
        let first = self.scroll as usize;
        let shown = c.macros.iter().enumerate().skip(first);
        for (i, m) in shown.take(rows as usize) {
            let y = TOP + (i - first) as i32 * MACRO_ROW;
            let state = if m.off { "Off" } else { "On" };
            self.button(pen, [x, y, 30, 18], state, at, Some(Do::SwitchMacro(i)));
            self.field(pen, [x + 34, y, 90, 18], &m.name, "Name", (i, true));
            let text = [x + 128, y, wide - 128 - 108, 18];
            self.field(pen, text, &m.text, "/command or message", (i, false));
            let bind = Bind::Macro(i);
            let key = binding(&m.key, self.bind == Some(bind), "Set key");
            self.button(pen, [end - 104, y, 80, 18], &key, at, Some(Do::Bind(bind)));
            self.button(
                pen,
                [end - 20, y, 20, 18],
                "X",
                at,
                Some(Do::DeleteMacro(i)),
            );
        }
        let (y, half) = (h - FOOTER, wide / 2 - 2);
        let add = (c.macros.len() < MAX_MACROS).then_some(Do::AddMacro);
        self.button(pen, [x, y, half, 18], "Add macro", at, add);
        let back = Some(Do::Go(Page::Modules));
        self.button(pen, [end - half, y, half, 18], "Back", at, back);
    }

    fn field(
        &mut self,
        pen: &mut Pen<'_>,
        rect: [i32; 4],
        value: &str,
        hint: &str,
        id: (usize, bool),
    ) {
        let focused = self.typing == Some(id);
        let theme = pen.theme;
        let border = if focused { theme.accent } else { theme.border };
        pen.panel(rect, 3, theme.sidebar, border);
        let [x, y, w, _] = rect;
        if value.is_empty() && !focused {
            let hint = pen.clip(hint, w - 8);
            pen.text(&hint, x + 4, y + 5, draw::MUTED);
        } else {
            // The end of a long line, where it's typed.
            let line = format!("{value}{}", if focused { "_" } else { "" });
            let fits = |from: &(usize, char)| pen.width(&line[from.0..]) <= w - 8;
            let from = line.char_indices().find(fits).map_or(0, |(i, _)| i);
            pen.text(&line[from..], x + 4, y + 5, draw::HEADLINE);
        }
        self.parts.push((rect, Do::Type(id.0, id.1)));
    }

    fn edit_hud(&mut self, pen: &mut Pen<'_>, at: [i32; 2]) {
        let theme = pen.theme;
        for &(i, rect) in &self.boxes {
            let held = self.drag.is_some_and(|(dragged, _)| dragged == i);
            let strength = if held || inside(rect, at) { 1.0 } else { 0.35 };
            let line = with_alpha(theme.accent, strength);
            let [x, y, w, h] = rect;
            pen.fill([x, y, w, 1], line);
            pen.fill([x, y + h - 1, w, 1], line);
            pen.fill([x, y, 1, h], line);
            pen.fill([x + w - 1, y, 1, h], line);
        }
        let text = "Drag to move, right-click to put back";
        let width = pen.width(text) + 70;
        let x = (pen.size()[0] - width) / 2;
        pen.panel([x, 6, width, 22], 4, theme.sidebar, theme.border);
        pen.text(text, x + 8, 13, draw::SOFT);
        let done = Some(Do::Go(Page::Modules));
        self.button(pen, [x + width - 52, 8, 48, 18], "Done", at, done);
    }

    /// Returns whether one of the player's choices changed.
    pub fn press(&mut self, c: &mut Config, mouse: [f32; 2], button: i32) -> bool {
        let at = self.at(mouse);
        self.bind = None;
        self.typing = None;
        let part = self.parts.iter().rev().find(|(rect, _)| inside(*rect, at));
        let act = part.map(|(_, act)| *act);
        match (act, button) {
            (Some(Do::Toggle(i)), RIGHT) => {
                self.open = (self.open != Some(i)).then_some(i);
                false
            }
            (Some(act), LEFT) => self.act(c, act, at),
            (None, LEFT | RIGHT) => {
                let hit = self.boxes.iter().rev().find(|(_, r)| inside(*r, at));
                let Some(&(i, [x, y, _, _])) = hit else {
                    return false;
                };
                if button == LEFT {
                    self.drag = Some((i, [at[0] - x, at[1] - y]));
                    return false;
                }
                c.edit(i).place = None;
                true
            }
            _ => false,
        }
    }

    fn act(&mut self, c: &mut Config, act: Do, at: [i32; 2]) -> bool {
        match act {
            Do::Toggle(i) => c.toggle(i),
            Do::Set(i, n, value) => c.set(i, n, value),
            Do::Slide(slider, track) => {
                self.slider = Some((slider, track));
                self.slide(c, at[0]);
            }
            Do::Theme => c.theme = (c.theme + 1) % THEMES.len(),
            Do::AddMacro => {
                let name = format!("Macro {}", c.macros.len() + 1);
                c.macros.push(Macro {
                    name,
                    ..Macro::default()
                });
                // Down to the new one.
                self.scroll = i32::MAX;
                self.typing = Some((c.macros.len() - 1, false));
            }
            Do::DeleteMacro(i) => {
                if i < c.macros.len() {
                    c.macros.remove(i);
                }
            }
            Do::SwitchMacro(i) => {
                if let Some(m) = c.macros.get_mut(i) {
                    m.off = !m.off;
                }
            }
            Do::Bind(bind) => {
                self.bind = Some(bind);
                return false;
            }
            Do::Type(i, name) => {
                self.typing = Some((i, name));
                return false;
            }
            Do::Go(page) => {
                self.page = page;
                self.scroll = 0;
                return false;
            }
        }
        true
    }

    fn slide(&self, c: &mut Config, x: i32) {
        let Some((slider, [left, width])) = self.slider else {
            return;
        };
        let part = (f64::from(x - left) / f64::from(width.max(1))).clamp(0.0, 1.0);
        match slider {
            Slider::Setting(i, n) => {
                if let Kind::Slider { min, max, .. } = MODULES[i].settings[n].kind {
                    c.set(i, n, min + (max - min) * part);
                }
            }
            // Steps of 5%.
            Slider::Scale => c.scale = 0.5 + (part * 30.0).round() / 20.0,
            Slider::Opacity => c.opacity = (part * 20.0).round() / 20.0,
        }
    }

    /// The mouse moved with a button held, on a HUD of `hud`.
    pub fn dragged(&mut self, c: &mut Config, hud: [i32; 2], mouse: [f32; 2]) -> bool {
        let at = self.at(mouse);
        let Some((i, held)) = self.drag else {
            self.slide(c, at[0]);
            return self.slider.is_some();
        };
        let dragged = self.boxes.iter().find(|(b, _)| *b == i);
        let Some(&(_, [_, _, w, h])) = dragged else {
            return false;
        };
        let size = [w, h];
        let to = [0, 1].map(|a| (at[a] - held[a]).clamp(0, (hud[a] - size[a]).max(0)));
        c.move_to(i, to, size, hud);
        true
    }

    pub fn released(&mut self) {
        self.slider = None;
        self.drag = None;
    }

    pub fn scrolled(&mut self, amount: f64) {
        let step = if self.page == Page::Macros { 1.0 } else { 20.0 };
        self.scroll = (self.scroll - (amount * step) as i32).clamp(0, self.max_scroll);
    }

    /// A key while the menu is open: whether it's used here, and whether a choice changed.
    pub fn key(&mut self, c: &mut Config, key: &str) -> (bool, bool) {
        let key_id = key.strip_prefix("key.keyboard.").unwrap_or(key);
        if let Some(bind) = self.bind.take() {
            let key = match key_id {
                "escape" => return (true, false),
                "backspace" | "delete" => String::new(),
                _ => key.to_owned(),
            };
            match bind {
                Bind::Module(i) => c.edit(i).key = key,
                Bind::Macro(i) => {
                    if let Some(m) = c.macros.get_mut(i) {
                        m.key = key;
                    }
                }
            }
            return (true, true);
        }
        if let Some((i, name)) = self.typing {
            match key_id {
                "escape" | "enter" => self.typing = None,
                "tab" => self.typing = Some((i, !name)),
                "backspace" => {
                    if let Some(m) = c.macros.get_mut(i) {
                        let text = if name { &mut m.name } else { &mut m.text };
                        return (true, text.pop().is_some());
                    }
                }
                _ => {}
            }
            return (true, false);
        }
        if key_id == "escape" && self.page != Page::Modules {
            self.page = Page::Modules;
            self.scroll = 0;
            return (true, false);
        }
        (false, false)
    }

    pub fn typed(&mut self, c: &mut Config, ch: char) -> bool {
        let Some((i, name)) = self.typing else {
            return false;
        };
        let Some(m) = c.macros.get_mut(i) else {
            return false;
        };
        let (text, most) = if name {
            (&mut m.name, 24)
        } else {
            (&mut m.text, 256)
        };
        if ch.is_control() || ch == '§' || text.chars().count() >= most {
            return false;
        }
        text.push(ch);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::index;

    fn menu(page: Page) -> (Menu, Config) {
        let menu = Menu {
            scale: 1.0,
            page,
            ..Menu::default()
        };
        (menu, Config::default())
    }

    #[test]
    fn keys_read_as_people_say_them() {
        assert_eq!(key_name("key.keyboard.left.shift"), "Left Shift");
        assert_eq!(key_name("key.keyboard.g"), "G");
        assert_eq!(key_name("key.mouse.4"), "Mouse 4");
    }

    #[test]
    fn a_macro_is_typed_and_bound() {
        let (mut menu, mut c) = menu(Page::Macros);
        menu.parts.push(([0, 0, 10, 10], Do::AddMacro));
        assert!(menu.press(&mut c, [5.0, 5.0], LEFT));
        for ch in "/homes".chars() {
            assert!(menu.typed(&mut c, ch));
        }
        assert_eq!(menu.key(&mut c, "key.keyboard.backspace"), (true, true));
        assert_eq!(c.macros[0].text, "/home");
        menu.parts = vec![([0, 0, 10, 10], Do::Bind(Bind::Macro(0)))];
        menu.press(&mut c, [5.0, 5.0], LEFT);
        assert_eq!(menu.key(&mut c, "key.keyboard.g"), (true, true));
        assert_eq!(c.macros[0].key, "key.keyboard.g");
        // Escape goes back a page, then is the game's: it closes the menu.
        assert_eq!(menu.key(&mut c, "key.keyboard.escape"), (true, false));
        assert_eq!(menu.key(&mut c, "key.keyboard.escape"), (false, false));
    }

    #[test]
    fn a_slider_follows_the_mouse_until_released() {
        let (mut menu, mut c) = menu(Page::Modules);
        let track = Do::Slide(Slider::Opacity, [0, 100]);
        menu.parts.push(([0, 0, 100, 10], track));
        assert!(menu.press(&mut c, [50.0, 5.0], LEFT));
        assert_eq!(c.opacity, 0.5);
        assert!(menu.dragged(&mut c, [640, 360], [900.0, 80.0]));
        assert_eq!(c.opacity, 1.0);
        menu.released();
        assert!(!menu.dragged(&mut c, [640, 360], [0.0, 5.0]));
        assert_eq!(c.opacity, 1.0);
    }

    #[test]
    fn a_module_is_dragged_and_put_back() {
        let (mut menu, mut c) = menu(Page::Hud);
        let i = index("fps");
        menu.boxes.push((i, [4, 4, 40, 15]));
        menu.press(&mut c, [10.0, 10.0], LEFT);
        assert!(menu.dragged(&mut c, [640, 360], [9999.0, 16.0]));
        assert_eq!(c.position(i, [40, 15], [640, 360]), [600, 10]);
        menu.released();
        assert!(menu.press(&mut c, [10.0, 10.0], RIGHT));
        assert_eq!(c.stacked(i), Some(0));
    }
}
