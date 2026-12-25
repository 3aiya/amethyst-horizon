//! The look (`com.amethystclient.ui`): colours, rounded boxes, info chips. Coordinates are in HUD
//! pixels, which the pen scales.

use mod_api::DrawContext;

pub struct Theme {
    pub name: &'static str,
    pub accent: u32,
    pub accent_dark: u32,
    pub on_accent: u32,
    pub sidebar: u32,
    pub card: u32,
    pub hover: u32,
    pub border: u32,
}

const fn theme(name: &'static str, c: [u32; 7]) -> Theme {
    let [accent, accent_dark, on_accent, sidebar, card, hover, border] = c;
    Theme {
        name,
        accent,
        accent_dark,
        on_accent,
        sidebar,
        card,
        hover,
        border,
    }
}

pub const THEMES: [Theme; 4] = [
    theme(
        "Pink",
        [
            0xFFD1_6FDB,
            0xFF9B_4DB3,
            0xFF14_081A,
            0xFF0F_0C15,
            0xFF1D_1926,
            0xFF25_202F,
            0xFF2B_2537,
        ],
    ),
    theme(
        "Dark",
        [
            0xFFFF_00FF,
            0xFFC4_00C4,
            0xFF00_0000,
            0xFF09_090B,
            0xFF1B_1B20,
            0xFF23_2329,
            0xFF2A_2A30,
        ],
    ),
    theme(
        "Blue",
        [
            0xFF4C_9EFF,
            0xFF2A_76C8,
            0xFF04_101F,
            0xFF07_0C15,
            0xFF17_2134,
            0xFF1E_2A42,
            0xFF23_3149,
        ],
    ),
    theme(
        "Green",
        [
            0xFF3A_E07A,
            0xFF1F_A553,
            0xFF04_140A,
            0xFF06_0D0B,
            0xFF15_241C,
            0xFF1C_3126,
            0xFF21_362A,
        ],
    ),
];

pub const HEADLINE: u32 = 0xFFFA_FAFA;
pub const SOFT: u32 = 0xFFD4_D4D8;
pub const LABEL: u32 = 0xFFA1_A1AA;
pub const MUTED: u32 = 0xFF71_717A;
pub const GOOD: u32 = 0xFF34_D399;
pub const WARN: u32 = 0xFFFB_BF24;
pub const BAD: u32 = 0xFFEF_4444;

/// The font's line, and an info chip's height and padding.
pub const LINE: i32 = 9;
pub const CHIP: i32 = 15;
pub const CHIP_PAD: i32 = 5;

pub fn with_alpha(colour: u32, alpha: f64) -> u32 {
    ((alpha.clamp(0.0, 1.0) * 255.0) as u32) << 24 | colour & 0x00FF_FFFF
}

pub fn mix(a: u32, b: u32, t: f32) -> u32 {
    let t = t.clamp(0.0, 1.0);
    [24, 16, 8, 0].iter().fold(0, |out, shift| {
        let (x, y) = ((a >> shift & 0xFF) as f32, (b >> shift & 0xFF) as f32);
        out | ((x + (y - x) * t) as u32) << shift
    })
}

/// How far row `i` of a corner of radius `r` is set in.
fn inset(r: i32, i: i32) -> i32 {
    if i >= r {
        return 0;
    }
    let dy = f64::from(r - i) - 0.5;
    (f64::from(r) - (f64::from(r * r) - dy * dy).max(0.0).sqrt()).round() as i32
}

pub struct Pen<'a> {
    pub draw: &'a mut dyn DrawContext,
    pub scale: f32,
    pub theme: &'static Theme,
    /// The boxes' opacity.
    pub opacity: f64,
}

impl Pen<'_> {
    /// The screen in the pen's pixels.
    pub fn size(&self) -> [i32; 2] {
        self.draw.size().map(|s| (s / self.scale) as i32)
    }
    pub fn width(&self, text: &str) -> i32 {
        self.draw.text_width(text).ceil() as i32
    }
    pub fn fill(&mut self, [x, y, w, h]: [i32; 4], colour: u32) {
        if w > 0 && h > 0 && colour >> 24 != 0 {
            let s = self.scale;
            self.draw.fill(
                [x as f32 * s, y as f32 * s, w as f32 * s, h as f32 * s],
                colour,
            );
        }
    }
    pub fn text(&mut self, text: &str, x: i32, y: i32, colour: u32) {
        let s = self.scale;
        self.draw
            .text_scaled(text, [x as f32 * s, y as f32 * s], colour, true, s);
    }
    pub fn centred(&mut self, text: &str, middle: i32, y: i32, colour: u32) {
        let x = middle - self.width(text) / 2;
        self.text(text, x, y, colour);
    }
    /// `text` cut to `width` with dots.
    pub fn clip(&self, text: &str, width: i32) -> String {
        if self.width(text) <= width {
            return text.to_owned();
        }
        let mut chars: Vec<char> = text.chars().collect();
        while chars.pop().is_some() {
            let cut = chars.iter().collect::<String>() + "...";
            if self.width(&cut) <= width {
                return cut;
            }
        }
        String::new()
    }
    fn round(&mut self, [x, y, w, h]: [i32; 4], r: i32, colour: u32) {
        let r = r.min(w.min(h) / 2).max(0);
        for i in 0..r {
            let set = inset(r, i);
            self.fill([x + set, y + i, w - set * 2, 1], colour);
            self.fill([x + set, y + h - 1 - i, w - set * 2, 1], colour);
        }
        self.fill([x, y + r, w, h - r * 2], colour);
    }
    fn outline(&mut self, [x, y, w, h]: [i32; 4], r: i32, colour: u32) {
        let r = r.min(w.min(h) / 2).max(0);
        let edge = inset(r, 0);
        self.fill([x + edge, y, w - edge * 2, 1], colour);
        self.fill([x + edge, y + h - 1, w - edge * 2, 1], colour);
        for i in 1..r {
            let (outer, inner) = (inset(r, i), 1 + inset(r - 1, i - 1));
            let run = (inner - outer).max(1);
            for row in [y + i, y + h - 1 - i] {
                self.fill([x + outer, row, run, 1], colour);
                self.fill([x + w - outer - run, row, run, 1], colour);
            }
        }
        let side = r.max(1);
        self.fill([x, y + side, 1, h - side * 2], colour);
        self.fill([x + w - 1, y + side, 1, h - side * 2], colour);
    }
    /// A rounded box with a border of one pixel.
    pub fn panel(&mut self, rect: [i32; 4], r: i32, fill: u32, border: u32) {
        let [x, y, w, h] = rect;
        self.round([x + 1, y + 1, w - 2, h - 2], (r - 1).max(0), fill);
        self.outline(rect, r, border);
    }
    /// The HUD's box, at the chosen opacity.
    pub fn hud_box(&mut self, rect: [i32; 4], r: i32) {
        let fill = with_alpha(self.theme.card, self.opacity);
        let border = with_alpha(self.theme.border, self.opacity.max(0.4));
        self.panel(rect, r, fill, border);
    }
    pub fn chip_width(&self, label: &str, value: &str) -> i32 {
        let label = if label.is_empty() {
            0
        } else {
            self.width(label) + 4
        };
        CHIP_PAD * 2 + label + self.width(value)
    }
    pub fn chip(&mut self, at: [i32; 2], width: i32, label: &str, value: &str, dim: &str) {
        let [x, y] = at;
        self.hud_box([x, y, width, CHIP], 3);
        let (mut x, y) = (x + CHIP_PAD, y + (CHIP - LINE) / 2 + 1);
        if !label.is_empty() {
            self.text(label, x, y, LABEL);
            x += self.width(label) + 4;
        }
        self.text(value, x, y, HEADLINE);
        if !dim.is_empty() {
            x += self.width(value);
            self.text(dim, x, y, LABEL);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_mix_and_corners_round() {
        assert_eq!(mix(0xFF00_0000, 0xFFFF_FFFF, 0.0), 0xFF00_0000);
        assert_eq!(mix(0xFF00_0000, 0xFFFF_FFFF, 1.0), 0xFFFF_FFFF);
        assert_eq!(with_alpha(0xFF12_3456, 0.0), 0x0012_3456);
        assert_eq!((inset(4, 0), inset(4, 3), inset(4, 9)), (2, 0, 0));
        assert_eq!(inset(0, 0), 0);
    }
}
