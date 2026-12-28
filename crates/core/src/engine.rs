use crate::{config::Resolved, keys};
use std::collections::BTreeSet;

pub const UP: i32 = 0;
pub const DOWN: i32 = 1;

pub type Key = (u16, i32);

struct Held {
    since_ms: u64,
    used: bool,
}

/// Turns physical key events into virtual ones. Does no I/O.
///
/// Modifiers are sent lazily, together with the first key pressed while the
/// trigger is held. Desktops therefore never see a lone Super tap, which GNOME
/// would answer by opening the overview.
pub struct Engine {
    config: Resolved,
    held: Option<Held>,
    /// Modifiers currently pressed by us rather than by the user.
    injected: Vec<u16>,
    physical: BTreeSet<u16>,
    /// Keys currently pressed on the virtual keyboard.
    output: BTreeSet<u16>,
}

impl Engine {
    pub fn new(config: Resolved) -> Self {
        Self {
            config,
            held: None,
            injected: vec![],
            physical: BTreeSet::new(),
            output: BTreeSet::new(),
        }
    }

    /// Ctrl + Space + Escape, physically held: give the keyboard back.
    pub fn emergency_exit(&self) -> bool {
        [keys::LEFTCTRL, keys::SPACE, keys::ESC]
            .iter()
            .all(|k| self.physical.contains(k))
    }

    pub fn handle(&mut self, code: u16, value: i32, now_ms: u64) -> Vec<Key> {
        match value {
            DOWN => self.physical.insert(code),
            UP => self.physical.remove(&code),
            _ => false,
        };
        let mut out = vec![];
        if code == self.config.trigger {
            self.trigger(value, now_ms, &mut out);
        } else {
            self.other(code, value, &mut out);
        }
        for &(code, value) in &out {
            match value {
                DOWN => self.output.insert(code),
                UP => self.output.remove(&code),
                _ => false,
            };
        }
        out
    }

    fn trigger(&mut self, value: i32, now_ms: u64, out: &mut Vec<Key>) {
        match value {
            DOWN => {
                self.held = Some(Held {
                    since_ms: now_ms,
                    used: false,
                });
            }
            UP => {
                let Some(held) = self.held.take() else { return };
                for m in self.injected.drain(..).rev() {
                    // The user may be holding the same modifier by now.
                    if !self.physical.contains(&m) {
                        out.push((m, UP));
                    }
                }
                let short = now_ms.saturating_sub(held.since_ms) <= self.config.tap_timeout_ms;
                if let (false, true, Some(tap)) = (held.used, short, self.config.tap) {
                    out.extend([(tap, DOWN), (tap, UP)]);
                }
            }
            _ => {}
        }
    }

    fn other(&mut self, code: u16, value: i32, out: &mut Vec<Key>) {
        if value == DOWN {
            if let Some(held) = &mut self.held {
                held.used = true;
                if !keys::is_modifier(code) && self.injected.is_empty() {
                    for &m in &self.config.modifiers {
                        if !self.output.contains(&m) {
                            out.push((m, DOWN));
                            self.injected.push(m);
                        }
                    }
                }
            }
        }
        // While we hold a modifier, the physical one must not release it.
        if !self.injected.contains(&code) {
            out.push((code, value));
        }
    }

    /// Releases everything and forgets all state, e.g. when a keyboard vanishes.
    pub fn reset(&mut self) -> Vec<Key> {
        self.held = None;
        self.injected.clear();
        self.physical.clear();
        std::mem::take(&mut self.output)
            .into_iter()
            .map(|k| (k, UP))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Config;
    use keys::*;

    const X: u16 = 45;
    const Y: u16 = 21;

    fn engine() -> Engine {
        Engine::new(Config::default().resolve().unwrap())
    }

    fn run(e: &mut Engine, events: &[(u16, i32, u64)]) -> Vec<Key> {
        events
            .iter()
            .flat_map(|&(c, v, t)| e.handle(c, v, t))
            .collect()
    }

    const MODS_DOWN: [Key; 4] = [(LEFTCTRL, 1), (LEFTALT, 1), (LEFTSHIFT, 1), (LEFTMETA, 1)];
    const MODS_UP: [Key; 4] = [(LEFTMETA, 0), (LEFTSHIFT, 0), (LEFTALT, 0), (LEFTCTRL, 0)];

    #[test]
    fn normal_keys_pass_through() {
        let ev = [(X, 1, 0), (X, 2, 300), (X, 0, 310)];
        assert_eq!(run(&mut engine(), &ev), [(X, 1), (X, 2), (X, 0)]);
    }

    #[test]
    fn tap_sends_escape() {
        assert_eq!(
            run(&mut engine(), &[(CAPSLOCK, 1, 0), (CAPSLOCK, 0, 100)]),
            [(ESC, 1), (ESC, 0)]
        );
    }

    #[test]
    fn long_hold_alone_sends_nothing() {
        let ev = [(CAPSLOCK, 1, 0), (CAPSLOCK, 2, 250), (CAPSLOCK, 0, 900)];
        assert_eq!(run(&mut engine(), &ev), []);
    }

    #[test]
    fn hold_adds_all_modifiers_once() {
        let ev = [
            (CAPSLOCK, 1, 0),
            (X, 1, 20),
            (X, 0, 40),
            (Y, 1, 50),
            (Y, 0, 60),
            (CAPSLOCK, 0, 70),
        ];
        let mut want = MODS_DOWN.to_vec();
        want.extend([(X, 1), (X, 0), (Y, 1), (Y, 0)]);
        want.extend(MODS_UP);
        assert_eq!(run(&mut engine(), &ev), want);
    }

    #[test]
    fn key_held_before_trigger_still_allows_tap() {
        let ev = [(X, 1, 0), (CAPSLOCK, 1, 10), (X, 0, 20), (CAPSLOCK, 0, 30)];
        assert_eq!(
            run(&mut engine(), &ev),
            [(X, 1), (X, 0), (ESC, 1), (ESC, 0)]
        );
    }

    #[test]
    fn physical_shift_survives_hyper() {
        let mut e = engine();
        run(
            &mut e,
            &[(LEFTSHIFT, 1, 0), (CAPSLOCK, 1, 10), (X, 1, 20), (X, 0, 30)],
        );
        let up = e.handle(CAPSLOCK, 0, 40);
        assert!(!up.contains(&(LEFTSHIFT, 0)));
        assert_eq!(e.handle(LEFTSHIFT, 0, 50), [(LEFTSHIFT, 0)]);
        assert!(e.output.is_empty());
    }

    #[test]
    fn physical_modifier_pressed_during_hyper() {
        let mut e = engine();
        run(&mut e, &[(CAPSLOCK, 1, 0), (X, 1, 10), (LEFTCTRL, 1, 20)]);
        assert_eq!(e.handle(LEFTCTRL, 0, 30), []);
        run(&mut e, &[(X, 0, 40), (CAPSLOCK, 0, 50)]);
        assert!(e.output.is_empty());
    }

    #[test]
    fn reset_releases_everything() {
        let mut e = engine();
        run(&mut e, &[(CAPSLOCK, 1, 0), (X, 1, 10)]);
        assert_eq!(e.reset().len(), 5);
        assert_eq!(e.handle(CAPSLOCK, 0, 20), []);
    }

    #[test]
    fn emergency_chord() {
        let mut e = engine();
        run(&mut e, &[(LEFTCTRL, 1, 0), (SPACE, 1, 1)]);
        assert!(!e.emergency_exit());
        e.handle(ESC, 1, 2);
        assert!(e.emergency_exit());
    }
}
