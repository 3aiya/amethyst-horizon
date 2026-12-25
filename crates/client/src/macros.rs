//! Macros: a key that sends chat messages or commands (`com.amethystclient.macro`).

use crate::config::Macro;
use std::collections::{HashMap, VecDeque};

const SEPARATOR: &str = ";;";
const MAX_QUEUED: usize = 50;

/// Watches keys: each press counts once, and a key that was down when first seen doesn't.
#[derive(Default)]
pub struct Presses(HashMap<String, bool>);

impl Presses {
    /// The keys of `keys` just pressed.
    pub fn update<'a>(
        &mut self,
        keys: impl Iterator<Item = &'a str>,
        down: impl Fn(&str) -> bool,
    ) -> Vec<String> {
        let now: HashMap<String, bool> = keys
            .filter(|k| !k.is_empty())
            .map(|k| (k.to_owned(), down(k)))
            .collect();
        let was_down = |k: &str| self.0.get(k).copied().unwrap_or(true);
        let pressed = now
            .iter()
            .filter(|(k, down)| **down && !was_down(k))
            .map(|(k, _)| k.clone())
            .collect();
        self.0 = now;
        pressed
    }
}

/// The lines waiting to be sent.
#[derive(Default)]
pub struct Queue {
    lines: VecDeque<String>,
    wait: u32,
}

impl Queue {
    pub fn add(&mut self, m: &Macro) {
        for line in m.text.split(SEPARATOR).map(str::trim) {
            if !line.is_empty() && self.lines.len() < MAX_QUEUED {
                self.lines.push_back(line.to_owned());
            }
        }
    }

    /// The line to send this tick; the next comes `delay` ticks later, for servers' chat limits.
    pub fn next(&mut self, delay: u32) -> Option<String> {
        if self.wait > 0 {
            self.wait -= 1;
            return None;
        }
        let line = self.lines.pop_front()?;
        self.wait = delay;
        Some(line)
    }

    /// A line [`next`](Self::next) gave that couldn't go yet.
    pub fn put_back(&mut self, line: String) {
        self.lines.push_front(line);
        self.wait = 0;
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_go_out_one_by_one() {
        let mut q = Queue::default();
        q.add(&Macro {
            text: "/home ;; hello;; ".into(),
            ..Macro::default()
        });
        let sent: Vec<_> = (0..5).map(|_| q.next(2)).collect();
        let hello = Some("hello".to_owned());
        assert_eq!(sent, [Some("/home".to_owned()), None, None, hello, None]);
    }

    #[test]
    fn a_held_key_fires_once() {
        let mut p = Presses::default();
        let ticks = [true, false, true, true, false, true];
        let fired = ticks.map(|down| p.update(["key.keyboard.g"].into_iter(), |_| down).len());
        assert_eq!(fired, [0, 0, 1, 0, 0, 1]);
    }
}
