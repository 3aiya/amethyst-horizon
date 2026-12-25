//! Macros: a key that sends chat messages or commands (`com.amethystclient.macro`).

use crate::config::Macro;
use std::collections::VecDeque;

const SEPARATOR: &str = ";;";
const MAX_QUEUED: usize = 50;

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
}
