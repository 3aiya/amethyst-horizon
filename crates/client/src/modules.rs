//! Every module and its settings, as the Fabric mod has them (`com.amethystclient.hud.modules`).

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Category {
    Server,
    Info,
    World,
    Render,
    Player,
    Misc,
}

impl Category {
    pub const ALL: [Self; 6] = [
        Self::Server,
        Self::Info,
        Self::World,
        Self::Render,
        Self::Player,
        Self::Misc,
    ];
    pub fn name(self) -> &'static str {
        match self {
            Self::Server => "Server",
            Self::Info => "Info",
            Self::World => "World",
            Self::Render => "Render",
            Self::Player => "Player",
            Self::Misc => "Misc",
        }
    }
}

/// A setting's values are numbers: a toggle's 0 or 1, a mode's index, a slider's value.
#[derive(Clone, Copy, Debug)]
pub enum Kind {
    Toggle(bool),
    Mode(&'static [&'static str]),
    Slider {
        min: f64,
        max: f64,
        step: f64,
        default: f64,
        unit: Unit,
    },
}

#[derive(Clone, Copy, Debug)]
pub enum Unit {
    Pixels,
    Percent,
    Ticks,
}

#[derive(Clone, Copy, Debug)]
pub struct Setting {
    pub key: &'static str,
    pub name: &'static str,
    pub kind: Kind,
}

impl Setting {
    pub fn default(&self) -> f64 {
        match self.kind {
            Kind::Toggle(on) => f64::from(u8::from(on)),
            Kind::Mode(_) => 0.0,
            Kind::Slider { default, .. } => default,
        }
    }
    /// `value` as this setting can have it.
    pub fn clean(&self, value: f64) -> f64 {
        if !value.is_finite() {
            return self.default();
        }
        match self.kind {
            Kind::Toggle(_) => f64::from(u8::from(value != 0.0)),
            Kind::Mode(options) => value.floor().clamp(0.0, options.len() as f64 - 1.0),
            Kind::Slider { min, max, step, .. } => {
                (min + ((value - min) / step).round() * step).clamp(min, max)
            }
        }
    }
    pub fn shown(&self, value: f64) -> String {
        match self.kind {
            Kind::Toggle(_) => if value != 0.0 { "On" } else { "Off" }.to_owned(),
            Kind::Mode(options) => options[value as usize].to_owned(),
            Kind::Slider { unit, .. } => match unit {
                Unit::Pixels => format!("{value:.0} px"),
                Unit::Percent => format!("{:.0}%", value * 100.0),
                Unit::Ticks => format!("{value:.0} ticks"),
            },
        }
    }
}

/// Where a HUD module starts: pinned to a point of the screen (0 left or top, 1 right or bottom)
/// with an offset, or in the top-left stack at a place of its own.
#[derive(Clone, Copy, Debug)]
pub enum Place {
    At([f64; 2], [i32; 2]),
    Stack(u8),
}

pub struct Module {
    pub id: &'static str,
    pub name: &'static str,
    pub about: &'static str,
    pub category: Category,
    pub on: bool,
    /// None for a module that draws nothing on the HUD.
    pub place: Option<Place>,
    pub settings: &'static [Setting],
}

/// The gap between a module and the screen's edge.
pub const MARGIN: i32 = 4;

const fn toggle(key: &'static str, name: &'static str, on: bool) -> Setting {
    Setting {
        key,
        name,
        kind: Kind::Toggle(on),
    }
}
const fn mode(key: &'static str, name: &'static str, options: &'static [&'static str]) -> Setting {
    Setting {
        key,
        name,
        kind: Kind::Mode(options),
    }
}
const LABEL: Setting = toggle("label", "Show label", true);

const fn module(
    id: &'static str,
    name: &'static str,
    about: &'static str,
    category: Category,
    on: bool,
    place: Option<Place>,
    settings: &'static [Setting],
) -> Module {
    Module {
        id,
        name,
        about,
        category,
        on,
        place,
        settings,
    }
}

use Category::{Info, Misc, Player, Render, Server, World};
use Place::{At, Stack};

pub const MODULES: &[Module] = &[
    module(
        "styled_scoreboard",
        "Styled Scoreboard",
        "The Amethyst panels instead of the vanilla sidebar",
        Server,
        true,
        None,
        &[
            mode("side", "Side", &["Right", "Left"]),
            toggle("title", "Show title", true),
            toggle("footer", "Show footer", true),
            Setting {
                key: "background",
                name: "Background",
                kind: Kind::Slider {
                    min: 0.0,
                    max: 1.0,
                    step: 0.05,
                    default: 0.8,
                    unit: Unit::Percent,
                },
            },
            toggle("everywhere", "On every server", false),
        ],
    ),
    module(
        "hide_scoreboard",
        "Hide Scoreboard",
        "Hides the sidebar scoreboard",
        Server,
        false,
        None,
        &[],
    ),
    module(
        "hide_boss_bar",
        "Hide Boss Bar",
        "Hides the boss bars at the top of the screen",
        Server,
        false,
        None,
        &[],
    ),
    module(
        "hide_titles",
        "Hide Titles",
        "Hides the big titles and subtitles servers show",
        Server,
        false,
        None,
        &[],
    ),
    module(
        "chat_timestamps",
        "Chat Timestamps",
        "Shows when each chat message arrived",
        Server,
        false,
        None,
        &[
            toggle("24h", "24-hour clock", true),
            toggle("seconds", "Seconds", false),
        ],
    ),
    module(
        "hide_join_leave",
        "Hide Join/Leave",
        "Hides the messages when players join or leave",
        Server,
        false,
        None,
        &[],
    ),
    module(
        "auto_login",
        "Auto Login",
        "Logs you in on the Amethyst servers with your saved password",
        Server,
        true,
        None,
        &[],
    ),
    module(
        "keep_packs",
        "Instant Rejoin",
        "Keeps a server's resource pack loaded, so rejoining needs no reload",
        Server,
        true,
        None,
        &[],
    ),
    module(
        "fps",
        "FPS",
        "Frames per second",
        Info,
        false,
        Some(Stack(0)),
        &[LABEL],
    ),
    module(
        "ping",
        "Ping",
        "Your latency to the server",
        Info,
        false,
        Some(Stack(1)),
        &[LABEL],
    ),
    module(
        "cps",
        "CPS",
        "Clicks per second",
        Info,
        false,
        Some(Stack(3)),
        &[LABEL, mode("buttons", "Buttons", &["Both", "Left"])],
    ),
    module(
        "memory",
        "Memory",
        "RAM used by the game",
        Info,
        false,
        Some(Stack(5)),
        &[
            LABEL,
            mode("format", "Show as", &["Used", "Used / Max", "Percent"]),
        ],
    ),
    module(
        "coords",
        "Coordinates",
        "Position and facing",
        World,
        false,
        Some(Stack(2)),
        &[
            LABEL,
            toggle("facing", "Show facing", true),
            mode("format", "Format", &["Whole", "Decimal"]),
        ],
    ),
    module(
        "direction",
        "Direction",
        "The way you're facing",
        World,
        false,
        Some(Stack(7)),
        &[
            LABEL,
            mode("style", "Style", &["Full", "Short"]),
            toggle("axis", "Show axis", true),
        ],
    ),
    module(
        "speed",
        "Speed",
        "How fast you're moving",
        World,
        false,
        Some(Stack(8)),
        &[
            LABEL,
            mode("axes", "Measure", &["Horizontal", "3D"]),
            mode("unit", "Unit", &["b/s", "km/h"]),
        ],
    ),
    module(
        "server_watermark",
        "Watermark",
        "The Amethyst Community logo, on Amethyst servers only",
        Render,
        true,
        Some(At([1.0, 1.0], [-MARGIN, -MARGIN])),
        &[
            mode("style", "Style", &["Logo", "Text"]),
            Setting {
                key: "size",
                name: "Size",
                kind: Kind::Slider {
                    min: 40.0,
                    max: 200.0,
                    step: 5.0,
                    default: 65.0,
                    unit: Unit::Pixels,
                },
            },
            Setting {
                key: "opacity",
                name: "Opacity",
                kind: Kind::Slider {
                    min: 0.1,
                    max: 1.0,
                    step: 0.05,
                    default: 1.0,
                    unit: Unit::Percent,
                },
            },
        ],
    ),
    module(
        "module_list",
        "Module List",
        "Lists the modules you have on",
        Render,
        false,
        Some(At([1.0, 0.0], [-MARGIN, MARGIN])),
        &[
            mode("sort", "Sort by", &["Length", "Name", "Category"]),
            mode("color", "Colour", &["Gradient", "Accent", "White"]),
            toggle("background", "Background", true),
            toggle("bar", "Side bar", true),
        ],
    ),
    module(
        "armor",
        "Armour",
        "Armour and held item durability",
        Player,
        false,
        Some(At([1.0, 1.0], [-MARGIN, -33])),
        &[
            toggle("held", "Held item", true),
            toggle("durability", "Durability", true),
            mode("durability_format", "Durability as", &["Percent", "Bar"]),
        ],
    ),
    module(
        "keystrokes",
        "Keystrokes",
        "Movement keys and clicks",
        Player,
        false,
        Some(At([0.0, 0.5], [MARGIN, 0])),
        &[
            toggle("mouse", "Mouse buttons", true),
            toggle("space", "Space bar", true),
            Setting {
                key: "size",
                name: "Key size",
                kind: Kind::Slider {
                    min: 16.0,
                    max: 28.0,
                    step: 1.0,
                    default: 20.0,
                    unit: Unit::Pixels,
                },
            },
        ],
    ),
    module(
        "macros",
        "Macros",
        "Keys that send a chat message or command",
        Player,
        true,
        None,
        &[Setting {
            key: "delay",
            name: "Delay between lines",
            kind: Kind::Slider {
                min: 0.0,
                max: 40.0,
                step: 1.0,
                default: 10.0,
                unit: Unit::Ticks,
            },
        }],
    ),
    module(
        "clock",
        "Clock",
        "Your computer's time",
        Misc,
        false,
        Some(Stack(4)),
        &[
            LABEL,
            mode("format", "Format", &["24h", "12h"]),
            toggle("seconds", "Seconds", false),
        ],
    ),
    module(
        "session",
        "Session Time",
        "Time since you joined this world or server",
        Misc,
        false,
        Some(Stack(6)),
        &[LABEL],
    ),
];

pub fn index(id: &str) -> usize {
    MODULES
        .iter()
        .position(|m| m.id == id)
        .unwrap_or_else(|| panic!("no module {id}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_and_keys_are_unique_and_defaults_are_valid() {
        for (i, m) in MODULES.iter().enumerate() {
            assert_eq!(index(m.id), i);
            for (j, s) in m.settings.iter().enumerate() {
                assert_eq!(m.settings.iter().position(|o| o.key == s.key), Some(j));
                assert!(
                    (s.clean(s.default()) - s.default()).abs() < 1e-9,
                    "{} {}",
                    m.id,
                    s.key
                );
                assert!(!s.shown(s.default()).is_empty());
            }
        }
    }

    #[test]
    fn a_broken_value_becomes_one_the_setting_can_have() {
        let unit = MODULES[index("speed")].settings[2];
        assert_eq!(unit.clean(9.0), 1.0);
        assert_eq!(unit.clean(-3.0), 0.0);
        assert_eq!(unit.clean(f64::NAN), 0.0);
        let size = MODULES[index("keystrokes")].settings[2];
        assert_eq!(size.clean(17.4), 17.0);
        assert_eq!(size.clean(500.0), 28.0);
    }
}
