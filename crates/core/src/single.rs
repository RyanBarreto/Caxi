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
//! * Shift and AltGr are part of a shortcut: "1", "Shift+1" and "AltGr+1" are
//!   three different ones.
//! * After a dead key the next key is always delivered, so accents compose.
//! * Nothing about what is typed is kept: only which keys are currently down,
//!   and no history.

use crate::typing::{FocusKind, KeyPress};

/// Time after anything that may move the focus during which no focus answer is
/// trusted: applications move the focus a moment after the click or key.
pub const SETTLE_MS: u64 = 120;

/// A "this is not a text field" answer older than this is not trusted.
pub const FOCUS_TTL_MS: u64 = 1500;

/// A modifier held longer than this is not a tap. Generous on purpose: people
/// with limited dexterity release keys slowly.
pub const TAP_MAX_MS: u64 = 1000;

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
    /// A password field, a terminal or Caxi's own window.
    secure: bool,
    /// [`TypingProtection::Always`] is in force.
    act_in_text: bool,
}

impl FocusGate {
    /// Something may have moved the focus: forget what was known. Answers to
    /// questions asked before this moment are discarded.
    /// A system caret means typing, unless the user asked to act anyway.
    pub fn caret_blocks(&self, caret: bool) -> bool {
        caret && !self.act_in_text
    }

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
        self.secure = false;
        self.windows = windows;
        self.answered_at = now;
        true
    }

    /// Like [`Self::answer`], for a focus that may be reading a secret.
    pub fn answer_secure(
        &mut self,
        epoch: u64,
        kind: FocusKind,
        secure: bool,
        windows: Windows,
        now: u64,
    ) -> bool {
        let accepted = self.answer(epoch, kind, windows, now);
        if accepted {
            self.secure = secure;
        }
        accepted
    }

    /// Whether single keys also act in ordinary text fields.
    pub fn set_act_in_text(&mut self, on: bool) {
        self.act_in_text = on;
    }

    /// Whether a single key may be taken from the application right now.
    pub fn allows(&self, windows: Windows, now: u64) -> bool {
        let acceptable = match self.kind {
            FocusKind::NotText => true,
            FocusKind::Text => self.act_in_text && !self.secure,
            FocusKind::Unknown => false,
        };
        acceptable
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
    /// The left Ctrl that Windows invents when AltGr goes down.
    AltGrCtrl,
    /// Win and fake Shift events: never a shortcut, but they spoil a tap.
    OtherModifier,
}

/// What the platform knows at the moment of an event.
#[derive(Debug, Clone, Copy)]
pub struct Moment {
    pub now: u64,
    pub windows: Windows,
    /// Another key, modifier or mouse button is physically down. For a key
    /// that is not a modifier, Shift and AltGr do not count here.
    pub others_down: bool,
    /// Shift is held.
    pub shift: bool,
    /// AltGr (not Ctrl+Alt) is held.
    pub altgr: bool,
    /// The key of this event is a dead key of the active layout.
    pub dead_key: bool,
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

const VK_LSHIFT: usize = 0xA0;
const VK_LCTRL: usize = 0xA2;
const VK_LALT: usize = 0xA4;
const VK_RALT: usize = 0xA5;

/// Which of the two modifier keys a binding asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Any = 0,
    Left = 1,
    Right = 2,
}

fn side_of(vk: usize) -> Side {
    match vk {
        VK_LSHIFT | VK_LCTRL | VK_LALT => Side::Left,
        0xA1 | 0xA3 | VK_RALT => Side::Right,
        _ => Side::Any,
    }
}

/// The whole state of the single-key shortcuts.
pub struct SingleKeys {
    pub gate: FocusGate,
    /// Slot bound to each key, by `Shift | AltGr << 1`.
    keys: Box<[[Option<usize>; 4]; 256]>,
    ctrl: [Option<usize>; 3],
    alt: [Option<usize>; 3],
    shift: [Option<usize>; 3],
    presses: Box<[KeyPress; 256]>,
    candidate: Option<Candidate>,
    /// The invented Ctrl of AltGr is down: the right Alt is AltGr.
    altgr_ctrl: bool,
    /// A dead key was delivered and is waiting for its letter.
    composing: bool,
}

impl Default for SingleKeys {
    fn default() -> Self {
        Self {
            gate: FocusGate::default(),
            keys: Box::new([[None; 4]; 256]),
            ctrl: [None; 3],
            alt: [None; 3],
            shift: [None; 3],
            presses: Box::new([KeyPress::UP; 256]),
            candidate: None,
            altgr_ctrl: false,
            composing: false,
        }
    }
}

/// One binding: a non-modifier virtual-key code with the modifiers that make
/// its symbol, or a modifier on its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Trigger {
    Key { vk: u8, shift: bool, altgr: bool },
    Ctrl(Side),
    Alt(Side),
    Shift(Side),
}

impl Trigger {
    /// A key with no modifier.
    pub const fn key(vk: u8) -> Self {
        Trigger::Key {
            vk,
            shift: false,
            altgr: false,
        }
    }
}

fn chord(shift: bool, altgr: bool) -> usize {
    usize::from(shift) | usize::from(altgr) << 1
}

impl SingleKeys {
    /// Replaces the bindings. Keys already down keep what was decided for them.
    pub fn bind(&mut self, bindings: &[(Trigger, usize)]) {
        *self.keys = [[None; 4]; 256];
        (self.ctrl, self.alt, self.shift) = ([None; 3], [None; 3], [None; 3]);
        self.candidate = None;
        for &(trigger, slot) in bindings {
            match trigger {
                Trigger::Key { vk, shift, altgr } => {
                    self.keys[vk as usize][chord(shift, altgr)] = Some(slot);
                }
                Trigger::Ctrl(side) => self.ctrl[side as usize] = Some(slot),
                Trigger::Alt(side) => self.alt[side as usize] = Some(slot),
                Trigger::Shift(side) => self.shift[side as usize] = Some(slot),
            }
        }
    }

    pub fn has_bindings(&self) -> bool {
        [self.ctrl, self.alt, self.shift]
            .iter()
            .flatten()
            .any(Option::is_some)
            || self.keys.iter().flatten().any(Option::is_some)
    }

    /// Whether `vk` with these modifiers is a shortcut.
    pub fn is_bound_chord(&self, vk: usize, shift: bool, altgr: bool) -> bool {
        self.keys
            .get(vk)
            .is_some_and(|k| k[chord(shift, altgr)].is_some())
    }

    /// Whether `vk` takes part in any shortcut.
    pub fn is_bound_key(&self, vk: usize) -> bool {
        self.keys
            .get(vk)
            .is_some_and(|k| k.iter().any(Option::is_some))
    }

    /// Whether the right Alt going down now is AltGr.
    pub fn altgr_ctrl_down(&self) -> bool {
        self.altgr_ctrl
    }

    fn slot_of(&self, physical: Physical, vk: usize) -> Option<usize> {
        let sides = match physical {
            Physical::Ctrl => &self.ctrl,
            Physical::Alt => &self.alt,
            Physical::Shift => &self.shift,
            Physical::Key | Physical::AltGrCtrl | Physical::OtherModifier => return None,
        };
        let exact = match side_of(vk) {
            Side::Any => None,
            side => sides[side as usize],
        };
        // AltGr is only ever the right Alt asked for by name, never "Alt".
        if vk == VK_RALT && self.altgr_ctrl {
            exact
        } else {
            exact.or(sides[Side::Any as usize])
        }
    }

    pub fn key_down(&mut self, vk: usize, physical: Physical, m: Moment) -> Decision {
        let mut d = Decision::default();
        if physical == Physical::AltGrCtrl {
            // Part of AltGr: it spoils other taps, not the right Alt's own.
            self.altgr_ctrl = true;
            if self.candidate.as_ref().is_some_and(|c| c.vk != VK_RALT) {
                self.candidate = None;
            }
            return d;
        }
        if vk >= self.presses.len() {
            return d;
        }
        let allowed = !m.reserved
            && !self.gate.caret_blocks(m.caret)
            && !m.others_down
            && self.gate.allows(m.windows, m.now);
        let repeat = self.presses[vk].is_repeat(m.now);
        if physical != Physical::Key {
            self.presses[vk].down(m.now, || None); // modifiers are never consumed
            if self.candidate.as_ref().is_some_and(|c| c.vk == vk) && repeat {
                return d; // auto-repeat of the pending modifier
            }
            self.candidate = None;
            if let (false, true, Some(slot)) = (repeat, allowed, self.slot_of(physical, vk)) {
                self.candidate = Some(Candidate {
                    vk,
                    slot,
                    since: m.now,
                    epoch: self.gate.epoch(),
                });
                d.mask_menu = physical == Physical::Alt && !(vk == VK_RALT && self.altgr_ctrl);
            }
            return d;
        }
        self.candidate = None;
        let bound = self.keys[vk][chord(m.shift, m.altgr)];
        let take = allowed && !self.composing && bound.is_some();
        d.swallow = self.presses[vk].down(m.now, || take.then_some(0)).is_some();
        if !d.swallow {
            if !repeat {
                // The key after a dead key completes it; a dead key starts one.
                self.composing = m.dead_key && !self.composing;
            }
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
        if physical == Physical::AltGrCtrl {
            self.altgr_ctrl = false;
            return d;
        }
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
                && !self.gate.caret_blocks(m.caret)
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
        self.composing = false;
        self.gate.invalidate(now);
    }

    /// Wheel movement spoils a tap (Ctrl+wheel zooms).
    pub fn wheel(&mut self) {
        self.candidate = None;
    }

    /// Windows reported that the focus or the foreground window changed.
    pub fn focus_changed(&mut self, now: u64) {
        self.composing = false;
        self.gate.invalidate(now);
    }
}

#[cfg(test)]
#[path = "single_tests.rs"]
mod tests;
