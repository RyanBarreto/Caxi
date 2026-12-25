//! Single-key shortcuts and smart typing protection, without any Windows code.
//!
//! The platform feeds physical key, mouse and focus events into
//! [`SingleKeys`] and does what the returned [`Decision`] says. The rules:
//!
//! * A key is consumed only when the focused element was positively
//!   identified as *not* accepting text, that answer is recent, nothing moved
//!   the focus since it was asked for, and no other key or button is down.
//!   In every other case the key goes to the application.
//! * What is decided when a key goes down holds until it comes up: repeats
//!   and the release follow the press.
//! * Ctrl, Alt and Shift are never consumed. They act when released after a
//!   short tap during which nothing else happened.
//! * Nothing about what is typed is kept: only which keys are currently down,
//!   and no history.

use crate::typing::{FocusKind, KeyPress};

/// Time after anything that may move the focus during which no focus answer is
/// trusted: applications move the focus a moment after the click or key.
pub const SETTLE_MS: u64 = 120;

/// A "this is not a text field" answer older than this is not trusted.
pub const FOCUS_TTL_MS: u64 = 1500;

/// A modifier held longer than this is not a tap.
pub const TAP_MAX_MS: u64 = 700;

/// The foreground window and the window inside it that has keyboard focus.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Windows {
    pub foreground: isize,
    pub focus: isize,
}

/// What is known about the focus, and whether it may still be trusted.
#[derive(Debug, Default)]
pub struct FocusGate {
    kind: FocusKind,
    windows: Windows,
    answered_at: u64,
    changed_at: u64,
    epoch: u64,
}

impl FocusGate {
    /// Something may have moved the focus: forget what was known. Answers to
    /// questions asked before this moment are discarded.
    pub fn invalidate(&mut self, now: u64) {
        self.epoch = self.epoch.wrapping_add(1);
        self.kind = FocusKind::Unknown;
        self.changed_at = now;
    }

    pub fn epoch(&self) -> u64 {
        self.epoch
    }

    /// Whether enough time passed since the last change to ask again.
    pub fn settled(&self, now: u64) -> bool {
        now.saturating_sub(self.changed_at) >= SETTLE_MS
    }

    /// The answer to a question asked while the epoch was `epoch`. Returns
    /// `false` if it is outdated and was ignored.
    pub fn answer(&mut self, epoch: u64, kind: FocusKind, windows: Windows, now: u64) -> bool {
        if epoch != self.epoch {
            return false;
        }
        self.kind = kind;
        self.windows = windows;
        self.answered_at = now;
        true
    }

    /// Whether a single key may be taken from the application right now.
    pub fn allows(&self, windows: Windows, now: u64) -> bool {
        self.kind == FocusKind::NotText
            && windows.foreground != 0
            && windows == self.windows
            && now.saturating_sub(self.answered_at) <= FOCUS_TTL_MS
    }
}

/// Which physical key an event is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Physical {
    /// A key that is not a modifier.
    Key,
    Ctrl,
    Alt,
    Shift,
    /// Win, AltGr (right Alt and the left Ctrl Windows invents for it) and
    /// fake Shift events: never a shortcut, but they spoil a tap.
    OtherModifier,
}

/// What the platform knows at the moment of an event.
#[derive(Debug, Clone, Copy)]
pub struct Moment {
    pub now: u64,
    pub windows: Windows,
    /// Another key, modifier or mouse button is physically down.
    pub others_down: bool,
    /// A system text caret exists in the foreground window.
    pub caret: bool,
    /// Caxi is not keeping up with activations: stop taking keys.
    pub reserved: bool,
}

/// What the platform must do with a key event.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Decision {
    /// Do not deliver the event to the application.
    pub swallow: bool,
    /// Run the function bound to this slot.
    pub fire: Option<usize>,
    /// Alt is down and is a pending tap: press an unassigned key so that
    /// releasing Alt does not open the application's menu.
    pub mask_menu: bool,
    /// The event may move the focus: ask again after [`SETTLE_MS`].
    pub refocus: bool,
}

#[derive(Debug)]
struct Candidate {
    vk: usize,
    slot: usize,
    since: u64,
    epoch: u64,
}

/// The whole state of the single-key shortcuts.
pub struct SingleKeys {
    pub gate: FocusGate,
    /// Slot bound to each virtual-key code of a non-modifier key.
    keys: [Option<usize>; 256],
    ctrl: Option<usize>,
    alt: Option<usize>,
    shift: Option<usize>,
    presses: Box<[KeyPress; 256]>,
    candidate: Option<Candidate>,
}

impl Default for SingleKeys {
    fn default() -> Self {
        Self {
            gate: FocusGate::default(),
            keys: [None; 256],
            ctrl: None,
            alt: None,
            shift: None,
            presses: Box::new([KeyPress::UP; 256]),
            candidate: None,
        }
    }
}

/// One binding: a non-modifier virtual-key code, or a modifier.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Trigger {
    Key(u8),
    Ctrl,
    Alt,
    Shift,
}

impl SingleKeys {
    /// Replaces the bindings. Keys already down keep what was decided for them.
    pub fn bind(&mut self, bindings: &[(Trigger, usize)]) {
        self.keys = [None; 256];
        (self.ctrl, self.alt, self.shift) = (None, None, None);
        self.candidate = None;
        for &(trigger, slot) in bindings {
            match trigger {
                Trigger::Key(vk) => self.keys[vk as usize] = Some(slot),
                Trigger::Ctrl => self.ctrl = Some(slot),
                Trigger::Alt => self.alt = Some(slot),
                Trigger::Shift => self.shift = Some(slot),
            }
        }
    }

    pub fn has_bindings(&self) -> bool {
        self.ctrl.is_some()
            || self.alt.is_some()
            || self.shift.is_some()
            || self.keys.iter().any(Option::is_some)
    }

    pub fn is_bound_key(&self, vk: usize) -> bool {
        self.keys.get(vk).is_some_and(Option::is_some)
    }

    fn slot_of(&self, physical: Physical) -> Option<usize> {
        match physical {
            Physical::Ctrl => self.ctrl,
            Physical::Alt => self.alt,
            Physical::Shift => self.shift,
            Physical::Key | Physical::OtherModifier => None,
        }
    }

    pub fn key_down(&mut self, vk: usize, physical: Physical, m: Moment) -> Decision {
        let mut d = Decision::default();
        let Some(press) = self.presses.get_mut(vk) else {
            return d;
        };
        let allowed =
            !m.reserved && !m.caret && !m.others_down && self.gate.allows(m.windows, m.now);
        let repeat = press.is_repeat(m.now);
        if physical != Physical::Key {
            press.down(m.now, || None); // modifiers are never consumed
            if self.candidate.as_ref().is_some_and(|c| c.vk == vk) && repeat {
                return d; // auto-repeat of the pending modifier
            }
            self.candidate = None;
            if let (false, true, Some(slot)) = (repeat, allowed, self.slot_of(physical)) {
                self.candidate = Some(Candidate {
                    vk,
                    slot,
                    since: m.now,
                    epoch: self.gate.epoch(),
                });
                d.mask_menu = physical == Physical::Alt;
            }
            return d;
        }
        self.candidate = None;
        let bound = self.keys[vk];
        d.swallow = press
            .down(m.now, || (allowed && bound.is_some()).then_some(0))
            .is_some();
        if !d.swallow {
            // Tab, Enter, "/", a letter: any delivered key may move the focus.
            self.gate.invalidate(m.now);
            d.refocus = true;
        } else if !repeat {
            d.fire = bound;
        }
        d
    }

    pub fn key_up(&mut self, vk: usize, physical: Physical, m: Moment) -> Decision {
        let mut d = Decision::default();
        let Some(press) = self.presses.get_mut(vk) else {
            return d;
        };
        d.swallow = press.up().is_some();
        if physical == Physical::Key {
            if !d.swallow {
                self.gate.invalidate(m.now);
                d.refocus = true;
            }
            return d;
        }
        if let Some(c) = self.candidate.take() {
            if c.vk == vk
                && m.now.saturating_sub(c.since) <= TAP_MAX_MS
                && c.epoch == self.gate.epoch()
                && !m.reserved
                && !m.caret
                && !m.others_down
                && self.gate.allows(m.windows, m.now)
            {
                d.fire = Some(c.slot);
            }
        }
        d
    }

    /// The release of `vk` was consumed elsewhere (a mode's hook).
    pub fn released_elsewhere(&mut self, vk: usize) {
        if let Some(press) = self.presses.get_mut(vk) {
            press.up();
        }
    }

    /// Whether `vk` is being held after having been consumed here.
    pub fn is_held_consumed(&self, vk: usize) -> bool {
        self.presses.get(vk).is_some_and(KeyPress::is_swallowed)
    }

    /// A mouse button changed: it spoils a tap and may move the focus.
    pub fn mouse_button(&mut self, now: u64) {
        self.candidate = None;
        self.gate.invalidate(now);
    }

    /// Wheel movement spoils a tap (Ctrl+wheel zooms).
    pub fn wheel(&mut self) {
        self.candidate = None;
    }

    /// Windows reported that the focus or the foreground window changed.
    pub fn focus_changed(&mut self, now: u64) {
        self.gate.invalidate(now);
    }
}

#[cfg(test)]
#[path = "single_tests.rs"]
mod tests;
