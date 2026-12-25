//! The sidebar scoreboard as the Amethyst panels (`com.amethystclient.scoreboard`): the title, the
//! lines, and the last line on its own when a blank one sets it apart.

use crate::draw::with_alpha;
use mod_api::{ClientHost, ClientSidebar, DrawContext, GuiDraw, Text};

const LINE: i32 = 11;
const PAD: [i32; 2] = [6, 5];
const GAP: i32 = 3;
const BACKGROUND: u32 = 0x001B_2614;
const BORDER: u32 = 0xFFA6_D86C;
const INNER: u32 = 0x55A6_D86C;

pub struct Style {
    pub left: bool,
    pub title: bool,
    pub footer: bool,
    pub background: f64,
}

/// Nothing to see: the TAB plugin's empty lines are often invisible letters, not spaces.
fn blank(text: &str) -> bool {
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        match c {
            // A legacy colour code and its letter.
            '§' => {
                chars.next();
            }
            '\u{115F}' | '\u{1160}' | '\u{3164}' | '\u{FFA0}' | '\u{2800}' | '\u{00AD}'
            | '\u{FEFF}' => {}
            '\u{200B}'..='\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2060}'..='\u{2064}' => {}
            c if c.is_whitespace() || c.is_control() => {}
            _ => return false,
        }
    }
    true
}

fn is_blank(text: &Text) -> bool {
    blank(&text.plain())
}

struct Panel {
    lines: Vec<Text>,
    centred: bool,
}

/// The panels, top to bottom.
fn panels(sidebar: ClientSidebar, style: &Style) -> Vec<Panel> {
    let mut body: Vec<Text> = sidebar.lines.into_iter().map(|l| l.name).collect();
    let mut footer = None;
    if let [.., above, last] = body.as_slice()
        && is_blank(above)
        && !is_blank(last)
    {
        footer = body.pop();
    }
    while body.last().is_some_and(is_blank) {
        body.pop();
    }
    let start = body.iter().take_while(|t| is_blank(t)).count();
    body.drain(..start);
    let title = (style.title && !is_blank(&sidebar.title)).then_some(sidebar.title);
    let footer = footer.filter(|_| style.footer);
    let single = |line: Option<Text>| Panel {
        lines: line.into_iter().collect(),
        centred: true,
    };
    let body = Panel {
        lines: body,
        centred: false,
    };
    [single(title), body, single(footer)]
        .into_iter()
        .filter(|panel| !panel.lines.is_empty())
        .collect()
}

pub fn draw(
    host: &dyn ClientHost,
    draw: &mut dyn DrawContext,
    sidebar: ClientSidebar,
    style: &Style,
) {
    let panels = panels(sidebar, style);
    let width = |t: &Text| host.text_width(t).unwrap_or(0);
    let Some(widest) = panels.iter().flat_map(|p| &p.lines).map(width).max() else {
        return;
    };
    let height = |panel: &Panel| panel.lines.len() as i32 * LINE - 2 + PAD[1] * 2;
    let gaps = (panels.len() as i32 - 1) * GAP;
    let total = panels.iter().map(height).sum::<i32>() + gaps;
    let w = widest + PAD[0] * 2;
    let [screen_w, screen_h] = draw.size().map(|s| s as i32);
    let x = if style.left { 3 } else { screen_w - 3 - w };
    let mut y = (screen_h - total) / 2;
    let mut ops = Vec::new();
    for panel in panels {
        let h = height(&panel);
        frame(&mut ops, [x, y, x + w, y + h], BORDER);
        ops.push(GuiDraw::Fill {
            x0: x + 1,
            y0: y + 1,
            x1: x + w - 1,
            y1: y + h - 1,
            color: with_alpha(BACKGROUND, style.background),
        });
        frame(&mut ops, [x + 2, y + 2, x + w - 2, y + h - 2], INNER);
        for (i, text) in panel.lines.into_iter().enumerate() {
            let left = if panel.centred {
                (w - width(&text)) / 2
            } else {
                PAD[0]
            };
            ops.push(GuiDraw::Text {
                text,
                x: x + left,
                y: y + PAD[1] + i as i32 * LINE,
                color: 0xFFFF_FFFF,
                shadow: true,
            });
        }
        y += h + GAP;
    }
    if let Err(e) = draw.gui_paint(&ops) {
        log::debug!("Amethyst Client: a scoreboard line can't be drawn: {e:?}");
    }
}

/// An outline without its corner pixels.
fn frame(ops: &mut Vec<GuiDraw>, [x0, y0, x1, y1]: [i32; 4], color: u32) {
    for [x0, y0, x1, y1] in [
        [x0 + 1, y0, x1 - 1, y0 + 1],
        [x0 + 1, y1 - 1, x1 - 1, y1],
        [x0, y0 + 1, x0 + 1, y1 - 1],
        [x1 - 1, y0 + 1, x1, y1 - 1],
    ] {
        ops.push(GuiDraw::Fill {
            x0,
            y0,
            x1,
            y1,
            color,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mod_api::ClientSidebarLine;

    fn split(title: &str, lines: &[&str], style: &Style) -> Vec<Vec<String>> {
        let line = |s: &&str| ClientSidebarLine::new(Text::literal(*s), Text::literal(""), 0);
        let sidebar = ClientSidebar::new(Text::literal(title), lines.iter().map(line).collect());
        panels(sidebar, style)
            .iter()
            .map(|p| p.lines.iter().map(Text::plain).collect())
            .collect()
    }

    #[test]
    fn a_line_set_apart_is_the_footer() {
        let all = Style {
            left: false,
            title: true,
            footer: true,
            background: 0.8,
        };
        let lines = [
            "§a",
            "Coins: 5",
            "\u{3164}",
            "Rank: VIP",
            " ",
            "amethyst.net",
        ];
        let expected = [
            vec!["LOBBY"],
            vec!["Coins: 5", "\u{3164}", "Rank: VIP"],
            vec!["amethyst.net"],
        ];
        assert_eq!(split("LOBBY", &lines, &all), expected);
        let bare = Style {
            title: false,
            footer: false,
            ..all
        };
        assert_eq!(split("LOBBY", &lines, &bare), expected[1..2]);
        assert!(split(" ", &["§r "], &bare).is_empty());
    }
}
