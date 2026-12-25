//! The HUD modules, drawn over the game's HUD.

use crate::config::Config;
use crate::draw::{self, CHIP, LINE, Pen, THEMES, mix, with_alpha};
use crate::modules::{MARGIN, MODULES};
use chrono::Local;
use mod_api::{ClientHost, DrawContext, EquipmentSlot, ItemStack};
use std::collections::VecDeque;
use std::time::{Duration, Instant};

/// Between modules in the top-left stack.
const STACK_GAP: i32 = 2;
const SPEED_TICKS: usize = 10;
pub const WATERMARK: &str = "horizon:gui/amethyst_watermark";
/// The logo's size in the atlas (`icons/watermark.png`).
const LOGO: [f32; 2] = [256.0, 91.0];
/// The keys drawn by Keystrokes, by their vanilla mapping.
const KEYS: [&str; 7] = [
    "key.forward",
    "key.left",
    "key.back",
    "key.right",
    "key.attack",
    "key.use",
    "key.jump",
];

/// What the modules measure over time.
pub struct Live {
    joined: Instant,
    last_position: Option<[f64; 3]>,
    distances: [f64; SPEED_TICKS],
    tick: usize,
    clicks: [VecDeque<Instant>; 2],
    mouse_down: [bool; 2],
    memory: Option<(Instant, Option<(u64, u64)>)>,
    /// How far each of [`KEYS`] is lit, and each module slid into the list.
    lit: [f32; KEYS.len()],
    slid: Vec<f32>,
    drawn: Instant,
}

impl Default for Live {
    fn default() -> Self {
        Self {
            joined: Instant::now(),
            last_position: None,
            distances: [0.0; SPEED_TICKS],
            tick: 0,
            clicks: Default::default(),
            mouse_down: [false; 2],
            memory: None,
            lit: [0.0; KEYS.len()],
            slid: vec![0.0; MODULES.len()],
            drawn: Instant::now(),
        }
    }
}

impl Live {
    pub fn join(&mut self) {
        self.joined = Instant::now();
        self.last_position = None;
        self.distances = [0.0; SPEED_TICKS];
    }

    pub fn moved(&mut self, to: [f64; 3], vertical: bool) {
        if let Some(from) = self.last_position {
            let dy = if vertical { to[1] - from[1] } else { 0.0 };
            let (dx, dz) = (to[0] - from[0], to[2] - from[2]);
            let distance = (dx * dx + dy * dy + dz * dz).sqrt();
            // A teleport isn't movement.
            self.distances[self.tick] = if distance > 10.0 { 0.0 } else { distance };
            self.tick = (self.tick + 1) % SPEED_TICKS;
        }
        self.last_position = Some(to);
    }

    /// Blocks a second, over the last half second.
    fn speed(&self) -> f64 {
        self.distances.iter().sum::<f64>() / SPEED_TICKS as f64 * 20.0
    }

    fn click(&mut self, button: usize, down: bool, counting: bool, now: Instant) {
        if down && !self.mouse_down[button] && counting {
            self.clicks[button].push_back(now);
        }
        self.mouse_down[button] = down;
        while let Some(first) = self.clicks[button].front()
            && now.duration_since(*first) >= Duration::from_secs(1)
        {
            self.clicks[button].pop_front();
        }
    }

    fn cps(&self, button: usize) -> usize {
        self.clicks[button].len()
    }

    /// Read once a second.
    fn memory(&mut self, now: Instant) -> Option<(u64, u64)> {
        match self.memory {
            Some((at, read)) if now.duration_since(at) < Duration::from_secs(1) => read,
            _ => {
                let read = amethyst_bridge::memory::used_and_total_mb();
                self.memory = Some((now, read));
                read
            }
        }
    }
}

/// Moves `value` to `to`, all the way from 0 to 1 in `seconds`.
fn ease(value: &mut f32, to: f32, elapsed: f32, seconds: f32) {
    let step = elapsed / seconds;
    *value = if *value < to {
        (*value + step).min(to)
    } else {
        (*value - step).max(to)
    };
}

/// The way a player of this yaw looks, and the axis that walks along.
fn facing(yaw: f32) -> (&'static str, &'static str) {
    match ((yaw / 90.0).round() as i32).rem_euclid(4) {
        0 => ("South", "+Z"),
        1 => ("West", "-X"),
        2 => ("North", "-Z"),
        _ => ("East", "+X"),
    }
}

/// The computer's time, in 12 or 24 hours, with or without seconds.
pub fn clock(twelve: bool, seconds: bool) -> String {
    let format = match (twelve, seconds) {
        (false, false) => "%H:%M",
        (false, true) => "%H:%M:%S",
        (true, false) => "%-I:%M %p",
        (true, true) => "%-I:%M:%S %p",
    };
    Local::now().format(format).to_string()
}

/// `text` with zeros for its digits, so a chip keeps its width as it counts.
fn widest(text: &str) -> String {
    text.chars()
        .map(|c| if c.is_ascii_digit() { '0' } else { c })
        .collect()
}

/// A module that is one chip: its label, value, the value's dim end, and what it's at least as
/// wide as.
struct Chip {
    label: &'static str,
    value: String,
    dim: String,
    least: &'static str,
}

fn chip(
    i: usize,
    c: &Config,
    live: &mut Live,
    host: &dyn ClientHost,
    now: Instant,
) -> Option<Chip> {
    let me = host.local_player().map(|p| p.entity());
    let yaw = || me.and_then(|e| e.rotation(host)).map_or(0.0, |r| r[0]);
    let mut dim = String::new();
    let (label, value, least) = match MODULES[i].id {
        "fps" => {
            let stats = host.client_session().client_frame_stats();
            let fps = stats.map_or(0.0, |s| s.fps).round();
            ("FPS", fps.to_string(), "000")
        }
        "ping" => {
            let session = host.client_session();
            let local = session.client_server().is_none_or(|s| s.integrated_local);
            let value = match session.client_latency() {
                _ if local => "Local".to_owned(),
                Some(ms) => format!("{ms} ms"),
                None => "--".to_owned(),
            };
            ("PING", value, "000 ms")
        }
        "cps" => {
            let left = live.cps(0);
            if c.value(i, "buttons") == 0.0 {
                ("CPS", format!("{left} | {}", live.cps(1)), "00 | 00")
            } else {
                ("CPS", left.to_string(), "00")
            }
        }
        "memory" => {
            let value = match (live.memory(now), c.value(i, "format") as u8) {
                (None, _) => "--".to_owned(),
                (Some((used, _)), 0) => format!("{used} MB"),
                (Some((used, total)), 1) => format!("{used}/{total} MB"),
                (Some((used, total)), _) => format!("{}%", used * 100 / total.max(1)),
            };
            ("MEM", value, "00%")
        }
        "coords" => {
            let at = me
                .and_then(|e| e.position(host))
                .unwrap_or([0.0, 64.0, 0.0]);
            let value = if c.value(i, "format") == 0.0 {
                at.map(|v| (v.floor() as i64).to_string())
            } else {
                at.map(|v| format!("{v:.1}"))
            };
            if c.flag(i, "facing") {
                dim = format!("  {}", &facing(yaw()).0[..1]);
            }
            ("XYZ", value.join(" "), "")
        }
        "direction" => {
            let (name, axis) = facing(yaw());
            let short = c.value(i, "style") != 0.0;
            if c.flag(i, "axis") {
                dim = format!(" {axis}");
            }
            let value = if short { &name[..1] } else { name };
            let least = if short { "W" } else { "North" };
            ("FACING", value.to_owned(), least)
        }
        "speed" => {
            let (speed, unit) = if c.value(i, "unit") == 0.0 {
                (live.speed(), "b/s")
            } else {
                (live.speed() * 3.6, "km/h")
            };
            ("SPEED", format!("{speed:.1} {unit}"), "00.0 b/s")
        }
        "clock" => {
            let time = clock(c.value(i, "format") != 0.0, c.flag(i, "seconds"));
            ("TIME", time, "")
        }
        "session" => {
            let s = now.duration_since(live.joined).as_secs();
            let value = if s >= 3600 {
                format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
            } else {
                format!("{}:{:02}", s / 60, s % 60)
            };
            ("SESSION", value, "")
        }
        _ => return None,
    };
    let label = if c.flag(i, "label") { label } else { "" };
    Some(Chip {
        label,
        value,
        dim,
        least,
    })
}

/// The worn armour and the held item, with the percent of durability left of those that wear.
fn worn(host: &dyn ClientHost, held: bool) -> Vec<(ItemStack, Option<u32>)> {
    let slots = [
        EquipmentSlot::Head,
        EquipmentSlot::Chest,
        EquipmentSlot::Legs,
        EquipmentSlot::Feet,
        EquipmentSlot::MainHand,
    ];
    slots[..if held { 5 } else { 4 }]
        .iter()
        .filter_map(|slot| host.local_equipment(*slot))
        .map(|stack| {
            let max = host.max_damage(stack.item()).filter(|max| *max > 0);
            let left = max.map(|max| max.saturating_sub(stack.damage()) * 100 / max);
            (stack, left)
        })
        .collect()
}

/// Draws every module that is on; `editing` shows those with nothing to show too, to be dragged.
/// Returns each drawn one's box, in HUD pixels.
pub fn draw(
    c: &Config,
    live: &mut Live,
    host: &dyn ClientHost,
    draw: &mut dyn DrawContext,
    amethyst: bool,
    editing: bool,
) -> Vec<(usize, [i32; 4])> {
    let now = Instant::now();
    let elapsed = now.duration_since(live.drawn).as_secs_f32().min(0.1);
    live.drawn = now;
    let playing = host.playing();
    for (button, key) in ["key.mouse.left", "key.mouse.right"].iter().enumerate() {
        live.click(button, host.is_key_down(key), playing, now);
    }
    for (i, key) in KEYS.iter().enumerate() {
        let down = playing && matches!(host.mapping_physical_down(key), Ok(Some(true)));
        ease(
            &mut live.lit[i],
            if down { 1.0 } else { 0.0 },
            elapsed,
            0.08,
        );
    }
    for i in 0..MODULES.len() {
        ease(
            &mut live.slid[i],
            if c.on(i) { 1.0 } else { 0.0 },
            elapsed,
            0.18,
        );
    }

    let mut pen = Pen {
        draw,
        scale: c.scale as f32,
        theme: &THEMES[c.theme],
        opacity: c.opacity,
    };
    let hud = pen.size();
    let mut boxes = Vec::new();
    // The top-left stack comes first, in its own order: a module that is off leaves no gap.
    let mut order: Vec<usize> = (0..MODULES.len())
        .filter(|&i| MODULES[i].place.is_some() && c.on(i))
        .collect();
    order.sort_by_key(|&i| c.stacked(i).unwrap_or(u8::MAX));
    let mut stack_y = MARGIN;
    for i in order {
        let mut place = |size: [i32; 2]| {
            if c.stacked(i).is_none() {
                let [x, y] = c.position(i, size, hud);
                // Keystrokes starts at the stack's side: under a long stack, not over it.
                let below = MODULES[i].id == "keystrokes" && !c.moved(i) && stack_y > MARGIN;
                let lowest = (hud[1] - size[1]).max(0);
                return [x, if below { y.max(stack_y).min(lowest) } else { y }];
            }
            let at = [MARGIN, stack_y];
            stack_y += size[1] + STACK_GAP;
            at
        };
        let drawn = if let Some(chip) = chip(i, c, live, host, now) {
            let value = pen.width(&widest(&chip.value)).max(pen.width(chip.least));
            let width = pen.chip_width(chip.label, &chip.dim) + value;
            let at = place([width, CHIP]);
            pen.chip(at, width, chip.label, &chip.value, &chip.dim);
            Some([at[0], at[1], width, CHIP])
        } else {
            match MODULES[i].id {
                "server_watermark" => watermark(&mut pen, c, i, amethyst || editing, &mut place),
                "module_list" => module_list(&mut pen, c, i, live, hud, &mut place),
                "armor" => armour(&mut pen, c, i, host, editing, &mut place),
                "keystrokes" => keystrokes(&mut pen, c, i, live, &mut place),
                _ => None,
            }
        };
        boxes.extend(drawn.map(|rect| (i, rect)));
    }
    boxes
}

/// Where a module of this size goes.
type Placed<'a> = &'a mut dyn FnMut([i32; 2]) -> [i32; 2];

fn watermark(
    pen: &mut Pen<'_>,
    c: &Config,
    i: usize,
    shown: bool,
    place: Placed<'_>,
) -> Option<[i32; 4]> {
    if !shown {
        return None;
    }
    if c.value(i, "style") == 0.0 {
        let w = c.value(i, "size") as i32;
        let h = (w as f32 * LOGO[1] / LOGO[0]).round() as i32;
        let [x, y] = place([w, h]);
        let tint = with_alpha(0x00FF_FFFF, c.value(i, "opacity"));
        let to = [x, y, w, h].map(|v| v as f32 * pen.scale);
        pen.draw
            .sprite(WATERMARK, [0.0, 0.0, LOGO[0], LOGO[1]], to, Some(tint));
        return Some([x, y, w, h]);
    }
    let (first, second) = ("Amethyst", " Client");
    let split = pen.width(first);
    let w = split + pen.width(second) + 10;
    let [x, y] = place([w, CHIP]);
    pen.hud_box([x, y, w, CHIP], 3);
    let accent = pen.theme.accent;
    pen.fill([x + 3, y, w - 6, 1], accent);
    pen.text(first, x + 5, y + 4, draw::LABEL);
    pen.text(second, x + 5 + split, y + 4, accent);
    Some([x, y, w, CHIP])
}

/// The modules that are on, a line each, sliding in and out at the side of the screen they're on.
fn module_list(
    pen: &mut Pen<'_>,
    c: &Config,
    me: usize,
    live: &Live,
    hud: [i32; 2],
    place: Placed<'_>,
) -> Option<[i32; 4]> {
    const ROW: i32 = 11;
    let bar = if c.flag(me, "bar") { 2 } else { 0 };
    let mut rows: Vec<(usize, i32)> = (0..MODULES.len())
        .filter(|&i| i != me && live.slid[i] > 0.01)
        .map(|i| (i, pen.width(MODULES[i].name) + 6 + bar))
        .collect();
    rows.sort_by(|a, b| {
        let (x, y) = (&MODULES[a.0], &MODULES[b.0]);
        let names = x.name.cmp(y.name);
        match c.value(me, "sort") as u8 {
            0 => b.1.cmp(&a.1).then(names),
            1 => names,
            _ => (x.category as u8).cmp(&(y.category as u8)).then(names),
        }
    });
    let height = |i: usize| (ROW as f32 * live.slid[i]).round() as i32;
    let w = rows.iter().map(|r| r.1).max()?;
    let h = rows.iter().map(|r| height(r.0)).sum();
    let [x, y] = place([w, h]);
    let right = x + w / 2 > hud[0] / 2;
    let last = (rows.len() - 1).max(1) as f32;
    let mut top = y;
    for (n, &(i, row)) in rows.iter().enumerate() {
        let slid = live.slid[i];
        let away = ((1.0 - slid) * (row + MARGIN) as f32).round() as i32;
        let left = if right { x + w - row + away } else { x - away };
        let accent = pen.theme.accent;
        let colour = match c.value(me, "color") as u8 {
            0 => mix(accent, pen.theme.accent_dark, n as f32 / last),
            1 => accent,
            _ => draw::HEADLINE,
        };
        let colour = with_alpha(colour, f64::from(slid));
        if c.flag(me, "background") {
            let back = with_alpha(pen.theme.sidebar, pen.opacity * f64::from(slid));
            pen.fill([left, top, row, height(i)], back);
        }
        if bar > 0 {
            let edge = if right { left + row - bar } else { left };
            pen.fill([edge, top, bar, height(i)], colour);
        }
        if slid > 0.3 {
            let text = left + 3 + if right { 0 } else { bar };
            pen.text(MODULES[i].name, text, top + 2, colour);
        }
        top += height(i);
    }
    Some([x, y, w, h])
}

fn armour(
    pen: &mut Pen<'_>,
    c: &Config,
    i: usize,
    host: &dyn ClientHost,
    editing: bool,
    place: Placed<'_>,
) -> Option<[i32; 4]> {
    const ROW: i32 = 17;
    let items = worn(host, c.flag(i, "held"));
    if items.is_empty() {
        if !editing {
            return None;
        }
        let w = pen.chip_width("", "No armour");
        let at = place([w, CHIP]);
        pen.chip(at, w, "", "No armour", "");
        return Some([at[0], at[1], w, CHIP]);
    }
    let percent = c.flag(i, "durability") && c.value(i, "durability_format") == 0.0;
    let bar = c.flag(i, "durability") && !percent;
    let w = 6 + 16 + if percent { 4 + pen.width("100%") } else { 0 };
    let h = 6 + items.len() as i32 * ROW - 1;
    let [x, y] = place([w, h]);
    pen.hud_box([x, y, w, h], 4);
    let mut row = y + 3;
    for (mut stack, left) in items {
        // As new, or the game's own durability bar would double this one.
        stack.clear_damage();
        let at = [x + 3, row].map(|v| v as f32 * pen.scale);
        pen.draw.item_stack(&stack, at, 16.0 * pen.scale);
        if let Some(left) = left {
            let colour = match left {
                51.. => draw::GOOD,
                21..=50 => draw::WARN,
                _ => draw::BAD,
            };
            if percent {
                let text = format!("{left}%");
                let end = x + w - 3 - pen.width(&text);
                pen.text(&text, end, row + 5, colour);
            } else if bar {
                pen.fill([x + 5, row + 15, 12, 1], 0xFF00_0000);
                pen.fill([x + 5, row + 15, (left as i32 * 12 + 50) / 100, 1], colour);
            }
        }
        row += ROW;
    }
    Some([x, y, w, h])
}

fn keystrokes(
    pen: &mut Pen<'_>,
    c: &Config,
    i: usize,
    live: &Live,
    place: Placed<'_>,
) -> Option<[i32; 4]> {
    const GAP: i32 = 2;
    const SPACE: i32 = 10;
    let key = c.value(i, "size") as i32;
    let step = key + GAP;
    let (mouse, space) = (c.flag(i, "mouse"), c.flag(i, "space"));
    let w = key * 3 + GAP * 2;
    let h = key * 2 + GAP + if mouse { step } else { 0 } + if space { GAP + SPACE } else { 0 };
    let [x, y] = place([w, h]);
    // A mouse button says its clicks a second while it's clicked.
    let button = |name: &str, clicks: usize| match clicks {
        0 => name.to_owned(),
        n => n.to_string(),
    };
    let mut keys = vec![
        (0, "W".to_owned(), [x + step, y, key, key]),
        (1, "A".to_owned(), [x, y + step, key, key]),
        (2, "S".to_owned(), [x + step, y + step, key, key]),
        (3, "D".to_owned(), [x + step * 2, y + step, key, key]),
    ];
    let mut row = y + step * 2;
    if mouse {
        let half = (w - GAP) / 2;
        let rest = [x + half + GAP, row, w - half - GAP, key];
        keys.push((4, button("LMB", live.cps(0)), [x, row, half, key]));
        keys.push((5, button("RMB", live.cps(1)), rest));
        row += step;
    }
    if space {
        keys.push((6, String::new(), [x, row, w, SPACE]));
    }
    for (n, name, rect) in keys {
        let lit = live.lit[n];
        let theme = pen.theme;
        let fill = mix(with_alpha(theme.card, pen.opacity), theme.accent, lit);
        let edge = with_alpha(theme.border, pen.opacity.max(0.4));
        let ink = mix(draw::HEADLINE, theme.on_accent, lit);
        pen.panel(rect, 3, fill, mix(edge, theme.accent, lit));
        let [kx, ky, kw, kh] = rect;
        if name.is_empty() {
            pen.fill([kx + kw / 2 - 8, ky + kh / 2, 16, 1], ink);
        } else {
            pen.centred(&name, kx + kw / 2, ky + (kh - LINE) / 2 + 1, ink);
        }
    }
    Some([x, y, w, h])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn speed_is_blocks_a_second_and_ignores_teleports() {
        let mut live = Live::default();
        for i in 0..=SPEED_TICKS {
            live.moved([i as f64 * 0.2, i as f64, 0.0], false);
        }
        assert!((live.speed() - 4.0).abs() < 1e-9);
        live.join();
        live.moved([0.0; 3], false);
        live.moved([500.0, 0.0, 0.0], false);
        assert_eq!(live.speed(), 0.0);
    }

    #[test]
    fn clicks_count_once_each_for_a_second() {
        let mut live = Live::default();
        let t = Instant::now();
        for down in [true, true, false, true] {
            live.click(0, down, true, t);
        }
        assert_eq!(live.cps(0), 2);
        let later = t + Duration::from_secs(1);
        live.click(0, false, true, later);
        assert_eq!(live.cps(0), 0);
        // A click in a screen isn't one of the player's.
        live.click(0, true, false, later);
        assert_eq!(live.cps(0), 0);
    }

    #[test]
    fn yaw_faces_as_the_game_says() {
        let names = [0.0, 90.0, 180.0, -90.0, 359.0, -180.0].map(|y| facing(y).0);
        assert_eq!(names, ["South", "West", "North", "East", "South", "North"]);
    }
}
