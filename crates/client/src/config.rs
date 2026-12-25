//! What the player chose: `horizon-mod-data/amethyst_client/client.json`.

use crate::modules::{MARGIN, MODULES, Place};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const MAX_MACROS: usize = 64;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Module {
    /// None: the module's own default.
    pub on: Option<bool>,
    /// The key that toggles it, by its vanilla name; empty for none.
    pub key: String,
    /// Where the player dragged it: a point of the screen and an offset. None: where it starts.
    pub place: Option<([f64; 2], [i32; 2])>,
    pub values: BTreeMap<String, f64>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Macro {
    pub name: String,
    /// A chat message, or a command from its `/`; `;;` separates lines.
    pub text: String,
    pub key: String,
    pub off: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub theme: usize,
    pub scale: f64,
    pub opacity: f64,
    pub modules: BTreeMap<String, Module>,
    pub macros: Vec<Macro>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            theme: 0,
            scale: 1.0,
            opacity: 0.75,
            modules: BTreeMap::new(),
            macros: Vec::new(),
        }
    }
}

impl Config {
    pub fn read(text: &str) -> Self {
        let mut config: Self = serde_json::from_str(text).unwrap_or_else(|e| {
            log::warn!("Amethyst Client: the settings can't be read, starting afresh: {e}");
            Self::default()
        });
        let finite = |v: f64, default: f64| if v.is_finite() { v } else { default };
        config.scale = finite(config.scale, 1.0).clamp(0.5, 2.0);
        config.opacity = finite(config.opacity, 0.75).clamp(0.0, 1.0);
        config.theme = config.theme.min(crate::draw::THEMES.len() - 1);
        config.macros.truncate(MAX_MACROS);
        config
    }

    pub fn write(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_default()
    }

    fn module(&self, i: usize) -> Option<&Module> {
        self.modules.get(MODULES[i].id)
    }

    pub fn edit(&mut self, i: usize) -> &mut Module {
        self.modules.entry(MODULES[i].id.to_owned()).or_default()
    }

    pub fn on(&self, i: usize) -> bool {
        self.module(i).and_then(|m| m.on).unwrap_or(MODULES[i].on)
    }

    pub fn toggle(&mut self, i: usize) {
        let on = !self.on(i);
        self.edit(i).on = Some(on);
    }

    pub fn key(&self, i: usize) -> &str {
        self.module(i).map_or("", |m| &m.key)
    }

    /// Module `i`'s setting `key`.
    pub fn value(&self, i: usize, key: &str) -> f64 {
        let Some(setting) = MODULES[i].settings.iter().find(|s| s.key == key) else {
            debug_assert!(false, "{} has no setting {key}", MODULES[i].id);
            return 0.0;
        };
        let saved = self.module(i).and_then(|m| m.values.get(key));
        saved.map_or(setting.default(), |v| setting.clean(*v))
    }

    pub fn flag(&self, i: usize, key: &str) -> bool {
        self.value(i, key) != 0.0
    }

    pub fn set(&mut self, i: usize, setting: usize, value: f64) {
        let setting = &MODULES[i].settings[setting];
        let value = setting.clean(value);
        self.edit(i).values.insert(setting.key.to_owned(), value);
    }

    /// Whether the player dragged the module from where it starts.
    pub fn moved(&self, i: usize) -> bool {
        self.module(i).is_some_and(|m| m.place.is_some())
    }

    /// The module's place in the top-left stack, until it's dragged out of it.
    pub fn stacked(&self, i: usize) -> Option<u8> {
        match (self.module(i).and_then(|m| m.place), MODULES[i].place) {
            (None, Some(Place::Stack(order))) => Some(order),
            _ => None,
        }
    }

    /// Where module `i` of `size` goes on a HUD of `hud`, kept on screen.
    pub fn position(&self, i: usize, size: [i32; 2], hud: [i32; 2]) -> [i32; 2] {
        let start = match MODULES[i].place {
            Some(Place::At(anchor, offset)) => (anchor, offset),
            _ => ([0.0, 0.0], [MARGIN, MARGIN]),
        };
        let (anchor, offset) = self.module(i).and_then(|m| m.place).unwrap_or(start);
        [0, 1].map(|a| {
            let free = hud[a] - size[a];
            ((anchor[a] * f64::from(free)).round() as i32)
                .saturating_add(offset[a])
                .clamp(0, free.max(0))
        })
    }

    /// Drags module `i` to `at`, pinned to the nearest third of the screen.
    pub fn move_to(&mut self, i: usize, at: [i32; 2], size: [i32; 2], hud: [i32; 2]) {
        let anchor = [0, 1].map(|a| {
            let middle = (f64::from(at[a]) + f64::from(size[a]) / 2.0) / f64::from(hud[a].max(1));
            if middle < 1.0 / 3.0 {
                0.0
            } else if middle > 2.0 / 3.0 {
                1.0
            } else {
                0.5
            }
        });
        let offset =
            [0, 1].map(|a| at[a] - (anchor[a] * f64::from(hud[a] - size[a])).round() as i32);
        self.edit(i).place = Some((anchor, offset));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::index;

    #[test]
    fn choices_survive_saving_and_junk_does_not() {
        let mut c = Config::default();
        let fps = index("fps");
        assert!(!c.on(fps) && c.on(index("auto_login")));
        c.toggle(fps);
        c.set(index("clock"), 1, 1.0);
        c.macros.push(Macro {
            name: "Home".into(),
            text: "/home".into(),
            ..Macro::default()
        });
        let read = Config::read(&c.write());
        assert!(read.on(fps));
        assert_eq!(read.value(index("clock"), "format"), 1.0);
        assert_eq!(read.macros, c.macros);

        let odd =
            Config::read(r#"{"scale":99,"theme":77,"modules":{"clock":{"values":{"format":12}}}}"#);
        assert_eq!((odd.scale, odd.theme), (2.0, crate::draw::THEMES.len() - 1));
        assert_eq!(odd.value(index("clock"), "format"), 1.0);
        assert_eq!(Config::read("not json").scale, 1.0);
    }

    #[test]
    fn a_dragged_module_keeps_its_place_when_the_window_changes() {
        let mut c = Config::default();
        let i = index("fps");
        assert_eq!(c.stacked(i), Some(0));
        let (size, hud) = ([40, 15], [640, 360]);
        c.move_to(i, [596, 341], size, hud);
        assert_eq!(c.stacked(i), None);
        assert_eq!(c.position(i, size, hud), [596, 341]);
        // Four pixels from the right and the bottom in a bigger window too.
        assert_eq!(c.position(i, size, [960, 540]), [916, 521]);
        assert_eq!(c.position(i, size, [20, 10]), [0, 0]);
    }
}
