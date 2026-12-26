//! Keyboard scrolling: settings, key bindings and the pure state machine that
//! turns held keys into wheel deltas. No OS code here, so the timing logic is
//! fully unit-tested.
//!
//! Units: one wheel notch = 120 units (`WHEEL_DELTA`). Positive `dy` scrolls
//! up, positive `dx` scrolls right (Windows convention).

use crate::i18n::Message;
use serde::{Deserialize, Serialize};

use crate::hotkey::Key;

pub const WHEEL_DELTA: f32 = 120.0;
pub const SPEED_COUNT: usize = 4;
/// Translation keys of the four speed names, slowest first.
pub const SPEED_NAME_KEYS: [&str; SPEED_COUNT] = [
    "speed.slow",
    "speed.normal",
    "speed.fast",
    "speed.very_fast",
];
/// Time constant of the optional smoothing of the ramp-up.
const SMOOTH_TAU_MS: f32 = 70.0;
/// A tick never integrates more than this (e.g. after the thread was stalled).
const MAX_DT_MS: u64 = 100;

/// Shortest / longest / default time the scroll indicator stays on screen when
/// it hides itself automatically.
pub const MIN_INDICATOR_DURATION_MS: u32 = 1_000;
pub const MAX_INDICATOR_DURATION_MS: u32 = 10_000;
pub const DEFAULT_INDICATOR_DURATION_MS: u32 = 3_000;
/// Length of the fade-out that ends the automatic display.
pub const INDICATOR_FADE_MS: u64 = 200;
/// Interval between two steps of the fade-out (about 60 per second).
pub const INDICATOR_FRAME_MS: u64 = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ScrollAction {
    Down,
    Up,
    Left,
    Right,
    Speed(u8),
    NextArea,
    Exit,
}

impl ScrollAction {
    /// Stable numeric code used to pass actions through OS messages.
    pub fn code(self) -> usize {
        match self {
            ScrollAction::Down => 0,
            ScrollAction::Up => 1,
            ScrollAction::Left => 2,
            ScrollAction::Right => 3,
            ScrollAction::Speed(i) => 4 + (i as usize).min(SPEED_COUNT - 1),
            ScrollAction::NextArea => 8,
            ScrollAction::Exit => 9,
        }
    }

    pub fn from_code(c: usize) -> Option<Self> {
        Some(match c {
            0 => ScrollAction::Down,
            1 => ScrollAction::Up,
            2 => ScrollAction::Left,
            3 => ScrollAction::Right,
            4..=7 => ScrollAction::Speed((c - 4) as u8),
            8 => ScrollAction::NextArea,
            9 => ScrollAction::Exit,
            _ => return None,
        })
    }
}

/// How wheel movement reaches the target application.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ScrollDelivery {
    /// `WM_MOUSEWHEEL` posted to the window under the scroll area (pointer does not move).
    #[default]
    WheelMessage,
    /// Real wheel input; the pointer is moved over the area and restored afterwards.
    WheelInput,
    /// UI Automation `ScrollPattern` (coarse steps, works without wheel support).
    UiaPattern,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ScrollKeys {
    pub down: Key,
    pub up: Key,
    pub left: Key,
    pub right: Key,
    pub speeds: [Key; SPEED_COUNT],
    pub next_area: Key,
    pub exit: Key,
}

impl Default for ScrollKeys {
    fn default() -> Self {
        Self {
            down: Key::Char('J'),
            up: Key::Char('K'),
            left: Key::Char('H'),
            right: Key::Char('L'),
            speeds: [
                Key::Char('1'),
                Key::Char('2'),
                Key::Char('3'),
                Key::Char('4'),
            ],
            next_area: Key::Char('N'),
            exit: Key::Escape,
        }
    }
}

impl ScrollKeys {
    pub fn bindings(&self) -> Vec<(Key, ScrollAction)> {
        let mut v = vec![
            (self.down, ScrollAction::Down),
            (self.up, ScrollAction::Up),
            (self.left, ScrollAction::Left),
            (self.right, ScrollAction::Right),
            (self.next_area, ScrollAction::NextArea),
            (self.exit, ScrollAction::Exit),
        ];
        for (i, k) in self.speeds.iter().enumerate() {
            v.push((*k, ScrollAction::Speed(i as u8)));
        }
        v
    }

    pub fn action_for(&self, key: Key) -> Option<ScrollAction> {
        self.bindings()
            .into_iter()
            .find(|(k, _)| *k == key)
            .map(|(_, a)| a)
    }

    /// Keys bound to more than one action.
    pub fn conflicts(&self) -> Vec<Key> {
        let b = self.bindings();
        let mut out = Vec::new();
        for (i, (k, _)) in b.iter().enumerate() {
            if b[i + 1..].iter().any(|(o, _)| o == k) && !out.contains(k) {
                out.push(*k);
            }
        }
        out
    }

    /// Only plain keys can be used while scrolling (no function keys, which
    /// would shadow application shortcuts; no Enter/Space/Tab).
    pub fn validate(&self) -> Result<(), Message> {
        for (k, _) in self.bindings() {
            let ok = matches!(
                k,
                Key::Char(_)
                    | Key::Escape
                    | Key::Up
                    | Key::Down
                    | Key::Left
                    | Key::Right
                    | Key::PageUp
                    | Key::PageDown
                    | Key::Home
                    | Key::End
            );
            if !ok {
                return Err(Message::new("scroll_keys.not_allowed").arg("key", k));
            }
        }
        let c = self.conflicts();
        if let Some(k) = c.first() {
            return Err(Message::new("scroll_keys.duplicate").arg("key", k));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ScrollSettings {
    /// Multipliers for the four speed keys.
    pub speeds: [f32; SPEED_COUNT],
    /// Index (0..=3) active when scroll mode starts.
    pub default_speed: u8,
    /// Wheel notches per second at 1x.
    pub sensitivity: f32,
    pub smooth: bool,
    pub acceleration: bool,
    /// Time holding a key to reach `max_speed` when acceleration is on.
    pub accel_time_ms: u32,
    /// Upper bound of the effective multiplier.
    pub max_speed: f32,
    pub vertical: bool,
    pub horizontal: bool,
    pub delivery: ScrollDelivery,
    pub show_indicator: bool,
    /// Hide the indicator a few seconds after it last changed (scroll mode
    /// stays active). Only meaningful while `show_indicator` is on.
    pub auto_hide_indicator: bool,
    /// How long the indicator stays visible, in milliseconds
    /// (`MIN_INDICATOR_DURATION_MS..=MAX_INDICATOR_DURATION_MS`).
    pub indicator_duration_ms: u32,
    /// Leave scroll mode when another window takes the focus.
    pub exit_on_focus_change: bool,
    /// Let keys through while a text field has the focus.
    pub pass_through_in_text_fields: bool,
    pub keys: ScrollKeys,
}

impl Default for ScrollSettings {
    fn default() -> Self {
        Self {
            speeds: [0.5, 1.0, 2.0, 4.0],
            default_speed: 1,
            sensitivity: 8.0,
            smooth: true,
            acceleration: false,
            accel_time_ms: 800,
            max_speed: 8.0,
            vertical: true,
            horizontal: true,
            delivery: ScrollDelivery::default(),
            show_indicator: true,
            auto_hide_indicator: true,
            indicator_duration_ms: DEFAULT_INDICATOR_DURATION_MS,
            exit_on_focus_change: true,
            pass_through_in_text_fields: true,
            keys: ScrollKeys::default(),
        }
    }
}

impl ScrollSettings {
    /// Clamps values into sane ranges; returns warnings for what changed.
    pub fn repair(&mut self) -> Vec<Message> {
        let mut w = Vec::new();
        for s in self.speeds.iter_mut() {
            if !s.is_finite() || *s < 0.1 || *s > 20.0 {
                *s = s.clamp(0.1, 20.0);
                if !s.is_finite() {
                    *s = 1.0;
                }
                w.push(Message::new("repair.speed_range"));
            }
        }
        if (self.default_speed as usize) >= SPEED_COUNT {
            self.default_speed = 1;
            w.push(Message::new("repair.default_speed"));
        }
        if !self.sensitivity.is_finite() || !(1.0..=40.0).contains(&self.sensitivity) {
            self.sensitivity = if self.sensitivity.is_finite() {
                self.sensitivity.clamp(1.0, 40.0)
            } else {
                8.0
            };
            w.push(Message::new("repair.sensitivity"));
        }
        if !self.max_speed.is_finite() || !(0.5..=30.0).contains(&self.max_speed) {
            self.max_speed = if self.max_speed.is_finite() {
                self.max_speed.clamp(0.5, 30.0)
            } else {
                8.0
            };
            w.push(Message::new("repair.max_speed"));
        }
        self.accel_time_ms = self.accel_time_ms.clamp(100, 5000);
        if !(MIN_INDICATOR_DURATION_MS..=MAX_INDICATOR_DURATION_MS)
            .contains(&self.indicator_duration_ms)
        {
            self.indicator_duration_ms = self
                .indicator_duration_ms
                .clamp(MIN_INDICATOR_DURATION_MS, MAX_INDICATOR_DURATION_MS);
            w.push(Message::new("repair.indicator_time"));
        }
        if let Err(e) = self.keys.validate() {
            w.push(Message::new("repair.scroll_keys").msg("error", e));
            self.keys = ScrollKeys::default();
        }
        w
    }
}

/// What the on-screen scroll indicator should look like right now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IndicatorState {
    Hidden,
    Visible,
    /// Fading out; the value is the opacity (1..=254).
    Fading(u8),
}

/// Stable fingerprint of what the indicator says (text + dimmed flag). Two
/// equal fingerprints mean "nothing the user needs to be told again".
pub fn indicator_key(text: &str, dimmed: bool) -> u64 {
    use std::hash::{Hash, Hasher};
    // `DefaultHasher::new()` uses fixed keys, so the value is deterministic.
    let mut h = std::collections::hash_map::DefaultHasher::new();
    text.hash(&mut h);
    dimmed.hash(&mut h);
    h.finish()
}

/// Decides when the scroll indicator is shown, fading and hidden.
///
/// Pure state machine driven by a millisecond clock supplied by the caller, so
/// it needs no OS timer of its own and is fully unit-tested:
///
/// * `show_indicator = false`: never visible.
/// * `show_indicator` and not `auto_hide_indicator`: always visible.
/// * both on: visible for `indicator_duration_ms` after the last *change*,
///   then fades for [`INDICATOR_FADE_MS`], then hidden.
///
/// A change is a different [`indicator_key`] (speed, mode, area, pause) or an
/// explicit [`IndicatorTimer::restart`]. Repeating the same content (what
/// ordinary scrolling does on every tick) never restarts the countdown.
#[derive(Debug, Clone)]
pub struct IndicatorTimer {
    show: bool,
    auto_hide: bool,
    duration_ms: u64,
    content: Option<u64>,
    shown_at: Option<u64>,
}

impl IndicatorTimer {
    pub fn new(cfg: &ScrollSettings) -> Self {
        let mut t = Self {
            show: false,
            auto_hide: false,
            duration_ms: 0,
            content: None,
            shown_at: None,
        };
        t.apply(cfg);
        t
    }

    fn apply(&mut self, cfg: &ScrollSettings) {
        self.show = cfg.show_indicator;
        self.auto_hide = cfg.auto_hide_indicator;
        self.duration_ms = u64::from(
            cfg.indicator_duration_ms
                .clamp(MIN_INDICATOR_DURATION_MS, MAX_INDICATOR_DURATION_MS),
        );
    }

    /// Applies new settings (e.g. the user pressed "Aplicar" or a site profile
    /// was detected). Switching automatic hiding on counts as a change.
    pub fn reconfigure(&mut self, cfg: &ScrollSettings, now_ms: u64) {
        let was_auto = self.show && self.auto_hide;
        self.apply(cfg);
        if self.show && self.auto_hide && !was_auto {
            self.shown_at = Some(now_ms);
        }
    }

    /// Whether the indicator is enabled at all (`show_indicator`).
    pub fn enabled(&self) -> bool {
        self.show
    }

    /// Reports the current content. Returns `true` when it differs from the
    /// previous one, in which case the countdown starts over.
    pub fn touch(&mut self, key: u64, now_ms: u64) -> bool {
        if self.content == Some(key) {
            return false;
        }
        self.content = Some(key);
        self.shown_at = Some(now_ms);
        true
    }

    /// Starts the countdown over even though the content is the same (the user
    /// pressed a speed key, asking to see the state).
    pub fn restart(&mut self, now_ms: u64) {
        self.shown_at = Some(now_ms);
    }

    pub fn state(&self, now_ms: u64) -> IndicatorState {
        if !self.show {
            return IndicatorState::Hidden;
        }
        if !self.auto_hide {
            return IndicatorState::Visible;
        }
        let Some(start) = self.shown_at else {
            return IndicatorState::Visible; // not started yet: never hide unseen
        };
        let elapsed = now_ms.saturating_sub(start);
        if elapsed < self.duration_ms {
            IndicatorState::Visible
        } else if elapsed < self.duration_ms + INDICATOR_FADE_MS {
            let into = elapsed - self.duration_ms;
            let alpha = 255 - (255 * into / INDICATOR_FADE_MS);
            IndicatorState::Fading(alpha.clamp(1, 254) as u8)
        } else {
            IndicatorState::Hidden
        }
    }

    /// How long until the state changes by itself: the remaining display time
    /// while visible, one animation frame while fading, `None` when nothing is
    /// pending. Lets the caller arm a single non-blocking OS timer instead of
    /// polling.
    pub fn next_check_ms(&self, now_ms: u64) -> Option<u64> {
        match self.state(now_ms) {
            IndicatorState::Fading(_) => Some(INDICATOR_FRAME_MS),
            IndicatorState::Visible if self.is_counting_down(now_ms) => {
                let start = self.shown_at?;
                let fade_starts = start + self.duration_ms;
                Some(fade_starts.saturating_sub(now_ms).max(1))
            }
            _ => None,
        }
    }

    /// True while a fade is running, i.e. when a fast repaint timer is useful.
    pub fn is_fading(&self, now_ms: u64) -> bool {
        matches!(self.state(now_ms), IndicatorState::Fading(_))
    }

    /// True while the state will change by itself (visible with a countdown, or
    /// fading), so the caller knows whether it must keep checking the clock.
    pub fn is_counting_down(&self, now_ms: u64) -> bool {
        self.show
            && self.auto_hide
            && self.shown_at.is_some()
            && self.state(now_ms) != IndicatorState::Hidden
    }
}

/// Wheel movement produced by one tick.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Delta {
    pub dx: i32,
    pub dy: i32,
}

impl Delta {
    pub fn is_zero(&self) -> bool {
        self.dx == 0 && self.dy == 0
    }
}

/// Turns held direction keys into wheel deltas.
pub struct Scroller {
    cfg: ScrollSettings,
    speed: usize,
    /// down, up, left, right
    held_since: [Option<u64>; 4],
    last_ms: Option<u64>,
    vel: [f32; 2], // current velocity (units/s): x, y; sign = wheel sign
    carry: [f32; 2],
}

impl Scroller {
    pub fn new(cfg: ScrollSettings) -> Self {
        let speed = (cfg.default_speed as usize).min(SPEED_COUNT - 1);
        Self {
            cfg,
            speed,
            held_since: [None; 4],
            last_ms: None,
            vel: [0.0; 2],
            carry: [0.0; 2],
        }
    }

    /// Swaps the settings (e.g. a site profile was detected) keeping the current speed.
    pub fn reconfigure(&mut self, cfg: ScrollSettings) {
        self.cfg = cfg;
    }

    pub fn speed_index(&self) -> usize {
        self.speed
    }

    pub fn set_speed(&mut self, idx: usize) {
        self.speed = idx.min(SPEED_COUNT - 1);
    }

    /// Multiplier of the selected speed (before acceleration).
    pub fn speed_multiplier(&self) -> f32 {
        self.cfg.speeds[self.speed]
    }

    pub fn any_held(&self) -> bool {
        self.held_since.iter().any(|h| h.is_some())
    }

    fn dir_index(a: ScrollAction) -> Option<usize> {
        match a {
            ScrollAction::Down => Some(0),
            ScrollAction::Up => Some(1),
            ScrollAction::Left => Some(2),
            ScrollAction::Right => Some(3),
            _ => None,
        }
    }

    pub fn key_down(&mut self, a: ScrollAction, now_ms: u64) {
        if let Some(i) = Self::dir_index(a) {
            if self.held_since[i].is_none() {
                self.held_since[i] = Some(now_ms);
                if self.last_ms.is_none() {
                    self.last_ms = Some(now_ms);
                }
            }
        }
    }

    /// Releasing a key stops its axis immediately (no inertia).
    pub fn key_up(&mut self, a: ScrollAction) {
        if let Some(i) = Self::dir_index(a) {
            self.held_since[i] = None;
            let (axis, pair) = if i < 2 { (1, [0, 1]) } else { (0, [2, 3]) };
            let still = pair.iter().any(|&j| self.held_since[j].is_some());
            if !still {
                self.vel[axis] = 0.0;
                self.carry[axis] = 0.0;
            }
        }
        if !self.any_held() {
            self.last_ms = None;
        }
    }

    pub fn release_all(&mut self) {
        self.held_since = [None; 4];
        self.vel = [0.0; 2];
        self.carry = [0.0; 2];
        self.last_ms = None;
    }

    fn effective_multiplier(&self, held_ms: u64) -> f32 {
        let base = self.cfg.speeds[self.speed];
        let cap = self.cfg.max_speed;
        let m = if self.cfg.acceleration {
            let ramp = (held_ms as f32 / self.cfg.accel_time_ms.max(1) as f32).clamp(0.0, 1.0);
            let peak = cap.max(base);
            base + (peak - base) * ramp
        } else {
            base
        };
        m.min(cap)
    }

    fn axis_target(&self, neg: usize, pos: usize, now_ms: u64, enabled: bool) -> f32 {
        if !enabled {
            return 0.0;
        }
        let dir = |i: usize| self.held_since[i].map(|t| now_ms.saturating_sub(t));
        match (dir(neg), dir(pos)) {
            (Some(_), Some(_)) | (None, None) => 0.0,
            (Some(ms), None) => -self.effective_multiplier(ms) * self.cfg.sensitivity * WHEEL_DELTA,
            (None, Some(ms)) => self.effective_multiplier(ms) * self.cfg.sensitivity * WHEEL_DELTA,
        }
    }

    /// Advances the clock to `now_ms` and returns the movement to deliver.
    /// Vertical: Down = negative `dy`. Horizontal: Right = positive `dx`.
    pub fn tick(&mut self, now_ms: u64) -> Delta {
        let Some(last) = self.last_ms else {
            return Delta::default();
        };
        let dt_ms = now_ms.saturating_sub(last).min(MAX_DT_MS);
        self.last_ms = Some(now_ms);
        let dt = dt_ms as f32 / 1000.0;

        let target = [
            self.axis_target(2, 3, now_ms, self.cfg.horizontal),
            self.axis_target(0, 1, now_ms, self.cfg.vertical),
        ];
        let mut out = [0i32; 2];
        for axis in 0..2 {
            let t = target[axis];
            if t == 0.0 {
                self.vel[axis] = 0.0;
                self.carry[axis] = 0.0;
                continue;
            }
            if self.cfg.smooth {
                let k = 1.0 - (-(dt_ms as f32) / SMOOTH_TAU_MS).exp();
                // The very first tick after a press already moves a little.
                let v = if self.vel[axis] == 0.0 {
                    t * 0.25
                } else {
                    self.vel[axis]
                };
                self.vel[axis] = v + (t - v) * k;
            } else {
                self.vel[axis] = t;
            }
            self.carry[axis] += self.vel[axis] * dt;
            let whole = self.carry[axis].trunc();
            self.carry[axis] -= whole;
            out[axis] = whole as i32;
        }
        Delta {
            dx: out[0],
            dy: out[1],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(s: &mut Scroller, from: u64, to: u64) -> (i64, i64) {
        let (mut x, mut y) = (0i64, 0i64);
        let mut t = from;
        while t < to {
            t += 16;
            let d = s.tick(t);
            x += d.dx as i64;
            y += d.dy as i64;
        }
        (x, y)
    }

    fn plain() -> ScrollSettings {
        ScrollSettings {
            smooth: false,
            ..Default::default()
        }
    }

    #[test]
    fn default_speeds_match_spec() {
        let s = ScrollSettings::default();
        assert_eq!(s.speeds, [0.5, 1.0, 2.0, 4.0]);
        assert_eq!(s.keys.down, Key::Char('J'));
        assert_eq!(s.keys.exit, Key::Escape);
        assert_eq!(s.default_speed, 1);
    }

    #[test]
    fn holding_down_scrolls_down_at_normal_speed() {
        let mut s = Scroller::new(plain());
        s.key_down(ScrollAction::Down, 0);
        let (x, y) = run(&mut s, 0, 1000);
        assert_eq!(x, 0);
        // 8 notches/s * 120 = 960 units in one second (±1 tick of rounding).
        assert!((-990..=-930).contains(&y), "y = {y}");
    }

    #[test]
    fn directions_and_axes() {
        let mut s = Scroller::new(plain());
        s.key_down(ScrollAction::Up, 0);
        assert!(run(&mut s, 0, 500).1 > 0);
        s.release_all();
        s.key_down(ScrollAction::Right, 600);
        let (x, y) = run(&mut s, 600, 1100);
        assert!(x > 0 && y == 0);
        s.release_all();
        s.key_down(ScrollAction::Left, 1200);
        assert!(run(&mut s, 1200, 1700).0 < 0);
    }

    #[test]
    fn speeds_scale_linearly() {
        let mut totals = Vec::new();
        for idx in 0..4 {
            let mut s = Scroller::new(plain());
            s.set_speed(idx);
            s.key_down(ScrollAction::Down, 0);
            totals.push(-run(&mut s, 0, 1000).1 as f32);
        }
        assert!((totals[0] * 2.0 - totals[1]).abs() < 20.0);
        assert!((totals[1] * 2.0 - totals[2]).abs() < 20.0);
        assert!((totals[2] * 2.0 - totals[3]).abs() < 20.0);
    }

    #[test]
    fn speed_can_change_while_holding() {
        let mut s = Scroller::new(plain());
        s.key_down(ScrollAction::Down, 0);
        let slow = -run(&mut s, 0, 500).1;
        s.set_speed(3);
        let fast = -run(&mut s, 500, 1000).1;
        assert!(fast > slow * 3, "slow={slow} fast={fast}");
    }

    #[test]
    fn release_stops_immediately() {
        let mut s = Scroller::new(ScrollSettings::default()); // smooth on
        s.key_down(ScrollAction::Down, 0);
        run(&mut s, 0, 300);
        s.key_up(ScrollAction::Down);
        assert_eq!(s.tick(316), Delta::default());
        assert_eq!(run(&mut s, 316, 800), (0, 0));
        assert!(!s.any_held());
    }

    #[test]
    fn smoothing_ramps_up_but_reaches_target() {
        let mut smooth = Scroller::new(ScrollSettings::default());
        let mut plain_s = Scroller::new(plain());
        smooth.key_down(ScrollAction::Down, 0);
        plain_s.key_down(ScrollAction::Down, 0);
        let early_smooth = run(&mut smooth, 0, 100).1.abs();
        let early_plain = run(&mut plain_s, 0, 100).1.abs();
        assert!(early_smooth < early_plain);
        let late_smooth = run(&mut smooth, 100, 1500).1.abs();
        let late_plain = run(&mut plain_s, 100, 1500).1.abs();
        assert!((late_smooth as f32) > late_plain as f32 * 0.95);
    }

    #[test]
    fn acceleration_increases_speed_up_to_max() {
        let cfg = ScrollSettings {
            acceleration: true,
            smooth: false,
            max_speed: 4.0,
            accel_time_ms: 1000,
            ..Default::default()
        };
        let mut s = Scroller::new(cfg);
        s.key_down(ScrollAction::Down, 0);
        let first = -run(&mut s, 0, 200).1;
        run(&mut s, 200, 1500);
        let later = -run(&mut s, 1500, 1700).1;
        assert!(later > first * 2, "first={first} later={later}");
        // Capped at 4x: 4 * 8 * 120 = 3840/s -> about 768 in 200 ms.
        assert!(later < 840, "later={later}");
    }

    #[test]
    fn max_speed_caps_even_without_acceleration() {
        let cfg = ScrollSettings {
            smooth: false,
            max_speed: 1.0,
            ..Default::default()
        };
        let mut s = Scroller::new(cfg);
        s.set_speed(3);
        s.key_down(ScrollAction::Down, 0);
        assert!(-run(&mut s, 0, 1000).1 < 1000);
    }

    #[test]
    fn disabled_axis_does_nothing_and_opposite_keys_cancel() {
        let cfg = ScrollSettings {
            horizontal: false,
            smooth: false,
            ..Default::default()
        };
        let mut s = Scroller::new(cfg);
        s.key_down(ScrollAction::Right, 0);
        assert_eq!(run(&mut s, 0, 500), (0, 0));
        s.key_down(ScrollAction::Down, 500);
        s.key_down(ScrollAction::Up, 500);
        assert_eq!(run(&mut s, 500, 1000), (0, 0));
    }

    #[test]
    fn long_stall_does_not_cause_a_jump() {
        let mut s = Scroller::new(plain());
        s.key_down(ScrollAction::Down, 0);
        s.tick(16);
        let d = s.tick(10_016); // 10 s later
        assert!(d.dy.abs() <= 100, "{d:?}");
    }

    #[test]
    fn key_bindings_resolve_and_detect_conflicts() {
        let k = ScrollKeys::default();
        assert_eq!(k.action_for(Key::Char('J')), Some(ScrollAction::Down));
        assert_eq!(k.action_for(Key::Char('3')), Some(ScrollAction::Speed(2)));
        assert_eq!(k.action_for(Key::Escape), Some(ScrollAction::Exit));
        assert_eq!(k.action_for(Key::Char('Z')), None);
        assert!(k.validate().is_ok());
        let bad = ScrollKeys {
            up: Key::Char('J'),
            ..Default::default()
        };
        assert_eq!(bad.conflicts(), vec![Key::Char('J')]);
        assert!(bad.validate().is_err());
        let fkey = ScrollKeys {
            down: Key::F(5),
            ..Default::default()
        };
        assert!(fkey.validate().is_err());
    }

    #[test]
    fn action_codes_roundtrip() {
        for c in 0..10 {
            assert_eq!(ScrollAction::from_code(c).unwrap().code(), c);
        }
        assert_eq!(ScrollAction::from_code(10), None);
    }

    #[test]
    fn repair_fixes_bad_values() {
        let mut s = ScrollSettings {
            speeds: [0.0, f32::NAN, 99.0, 1.0],
            default_speed: 9,
            sensitivity: -3.0,
            keys: ScrollKeys {
                up: Key::Char('J'),
                ..Default::default()
            },
            ..Default::default()
        };
        let w = s.repair();
        assert!(!w.is_empty());
        assert!(s
            .speeds
            .iter()
            .all(|v| v.is_finite() && *v >= 0.1 && *v <= 20.0));
        assert_eq!(s.default_speed, 1);
        assert_eq!(s.sensitivity, 1.0);
        assert!(s.keys.validate().is_ok());
    }

    #[test]
    fn toml_roundtrip() {
        let s = ScrollSettings::default();
        let t = toml::to_string(&s).unwrap();
        assert_eq!(toml::from_str::<ScrollSettings>(&t).unwrap(), s);
    }

    // ───────── indicator settings and timer ─────────

    fn timer(show: bool, auto: bool, ms: u32) -> IndicatorTimer {
        IndicatorTimer::new(&ScrollSettings {
            show_indicator: show,
            auto_hide_indicator: auto,
            indicator_duration_ms: ms,
            ..Default::default()
        })
    }

    #[test]
    fn indicator_defaults_are_auto_hide_after_three_seconds() {
        let s = ScrollSettings::default();
        assert!(s.show_indicator);
        assert!(s.auto_hide_indicator);
        assert_eq!(s.indicator_duration_ms, 3000);
    }

    #[test]
    fn old_scroll_settings_without_the_new_fields_load_with_defaults() {
        // A section written by an earlier Caxi knows nothing about auto-hide.
        let old = "show_indicator = false\nsensitivity = 12.0\n";
        let s: ScrollSettings = toml::from_str(old).unwrap();
        assert!(!s.show_indicator, "existing value is kept");
        assert_eq!(s.sensitivity, 12.0);
        assert!(s.auto_hide_indicator);
        assert_eq!(s.indicator_duration_ms, DEFAULT_INDICATOR_DURATION_MS);
    }

    #[test]
    fn indicator_duration_is_validated() {
        for (given, want) in [
            (0, 1000),
            (999, 1000),
            (1000, 1000),
            (7500, 7500),
            (10_000, 10_000),
            (10_001, 10_000),
            (u32::MAX, 10_000),
        ] {
            let mut s = ScrollSettings {
                indicator_duration_ms: given,
                ..Default::default()
            };
            let w = s.repair();
            assert_eq!(s.indicator_duration_ms, want, "given {given}");
            assert_eq!(w.is_empty(), given == want, "warning for {given}: {w:?}");
        }
    }

    #[test]
    fn indicator_toml_roundtrip_keeps_custom_values() {
        let s = ScrollSettings {
            auto_hide_indicator: false,
            indicator_duration_ms: 5000,
            ..Default::default()
        };
        let back: ScrollSettings = toml::from_str(&toml::to_string(&s).unwrap()).unwrap();
        assert_eq!(back, s);
    }

    #[test]
    fn indicator_is_visible_then_fades_then_hides() {
        let mut t = timer(true, true, 3000);
        assert!(t.touch(1, 1000));
        assert_eq!(t.state(1000), IndicatorState::Visible);
        assert_eq!(t.state(3999), IndicatorState::Visible);
        // 4000 ms = 3 s after the change: the fade starts (almost opaque).
        assert!(matches!(t.state(4000), IndicatorState::Fading(a) if a >= 250));
        assert!(matches!(t.state(4100), IndicatorState::Fading(a) if (100..160).contains(&a)));
        assert_eq!(t.state(4000 + INDICATOR_FADE_MS), IndicatorState::Hidden);
        assert_eq!(t.state(60_000), IndicatorState::Hidden);
    }

    #[test]
    fn fade_opacity_only_decreases() {
        let mut t = timer(true, true, 1000);
        t.touch(1, 0);
        let mut last = 255u8;
        for ms in 1000..1200 {
            match t.state(ms) {
                IndicatorState::Fading(a) => {
                    assert!(a <= last, "opacity went up at {ms}");
                    last = a;
                }
                other => panic!("unexpected {other:?} at {ms}"),
            }
        }
    }

    #[test]
    fn a_change_restarts_the_countdown_even_during_the_fade() {
        let mut t = timer(true, true, 3000);
        t.touch(1, 0);
        assert!(t.is_fading(3100));
        assert!(t.touch(2, 3100), "new speed = change");
        assert_eq!(t.state(3100), IndicatorState::Visible);
        assert_eq!(t.state(6000), IndicatorState::Visible);
        assert!(t.is_fading(6200));
        assert_eq!(t.state(6400), IndicatorState::Hidden);
    }

    #[test]
    fn repeating_the_same_content_does_not_restart_the_countdown() {
        // Ordinary scrolling refreshes the indicator constantly with the same text.
        let mut t = timer(true, true, 3000);
        assert!(t.touch(7, 0));
        for ms in (250..3000).step_by(250) {
            assert!(!t.touch(7, ms), "same content at {ms} ms");
        }
        assert!(t.is_fading(3100), "still ended on schedule");
        assert_eq!(t.state(3300), IndicatorState::Hidden);
        // ...and it stays hidden while nothing changes.
        assert!(!t.touch(7, 10_000));
        assert_eq!(t.state(10_000), IndicatorState::Hidden);
    }

    #[test]
    fn hidden_indicator_reappears_on_change_and_on_explicit_restart() {
        let mut t = timer(true, true, 1000);
        t.touch(1, 0);
        assert_eq!(t.state(5000), IndicatorState::Hidden);
        assert!(t.touch(2, 5000));
        assert_eq!(t.state(5000), IndicatorState::Visible);
        assert_eq!(t.state(7000), IndicatorState::Hidden);
        t.restart(8000); // same content, user pressed the speed key again
        assert_eq!(t.state(8000), IndicatorState::Visible);
    }

    #[test]
    fn show_indicator_off_never_shows() {
        let mut t = timer(false, true, 3000);
        t.touch(1, 0);
        t.restart(10);
        assert_eq!(t.state(0), IndicatorState::Hidden);
        assert!(!t.enabled());
        assert!(!t.is_counting_down(0));
    }

    #[test]
    fn auto_hide_off_keeps_the_indicator_for_the_whole_mode() {
        let mut t = timer(true, false, 3000);
        t.touch(1, 0);
        for ms in [0, 2999, 3000, 3200, 600_000] {
            assert_eq!(t.state(ms), IndicatorState::Visible, "at {ms}");
        }
        assert!(!t.is_counting_down(5000));
    }

    #[test]
    fn not_started_timer_never_hides_an_unseen_indicator() {
        let t = timer(true, true, 1000);
        assert_eq!(t.state(99_999), IndicatorState::Visible);
    }

    #[test]
    fn reconfigure_applies_new_duration_and_restarts_when_auto_hide_turns_on() {
        let mut t = timer(true, false, 3000);
        t.touch(1, 0);
        let cfg = ScrollSettings {
            auto_hide_indicator: true,
            indicator_duration_ms: 2000,
            ..Default::default()
        };
        t.reconfigure(&cfg, 50_000);
        assert_eq!(t.state(51_999), IndicatorState::Visible);
        assert!(t.is_fading(52_050));
        // A new duration alone does not restart a running countdown.
        let cfg2 = ScrollSettings {
            indicator_duration_ms: 4000,
            ..cfg
        };
        t.reconfigure(&cfg2, 51_000);
        assert_eq!(t.state(53_999), IndicatorState::Visible);
        assert_eq!(t.state(54_300), IndicatorState::Hidden);
    }

    #[test]
    fn out_of_range_duration_is_clamped_by_the_timer_too() {
        let mut t = timer(true, true, 0);
        t.touch(1, 0);
        assert_eq!(t.state(999), IndicatorState::Visible);
        assert!(t.is_fading(1000));
        let mut t = timer(true, true, u32::MAX);
        t.touch(1, 0);
        assert_eq!(t.state(9_999), IndicatorState::Visible);
        assert!(t.is_fading(10_000));
    }

    #[test]
    fn indicator_key_tells_contents_apart() {
        let a = indicator_key("Rolagem · Normal · 1×", false);
        assert_eq!(a, indicator_key("Rolagem · Normal · 1×", false));
        assert_ne!(a, indicator_key("Rolagem · Rápida · 2×", false));
        assert_ne!(a, indicator_key("Rolagem · Normal · 1×", true));
    }

    #[test]
    fn next_check_tells_when_to_wake_up() {
        let mut t = timer(true, true, 3000);
        assert_eq!(t.next_check_ms(0), None, "not started: nothing pending");
        t.touch(1, 1000);
        assert_eq!(t.next_check_ms(1000), Some(3000));
        assert_eq!(t.next_check_ms(2500), Some(1500));
        assert_eq!(
            t.next_check_ms(4000),
            Some(INDICATOR_FRAME_MS),
            "fading: one frame"
        );
        assert_eq!(t.next_check_ms(4300), None, "hidden: nothing pending");
        assert_eq!(timer(true, false, 3000).next_check_ms(0), None);
        assert_eq!(timer(false, true, 3000).next_check_ms(0), None);
    }
}
