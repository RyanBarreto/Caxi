//! Protection of normal typing while scroll mode is active.
//!
//! Scroll mode swallows letter and digit keys (J, K, H, L, 1-4, N by default).
//! Whether the user is typing in a text field is learned *asynchronously*
//! through UI Automation, so there are moments where Caxi does not know. The
//! rule implemented here is: **when the protection is enabled and the answer
//! is not known, fresh and negative, the keys pass through to the application.**
//!
//! Everything in this module is a pure function or state machine driven by a
//! millisecond clock supplied by the caller, so it is unit-tested on every OS.
//!
//! The window between moving into a text field and learning about it (finding
//! F-03 of `docs/security-audit-v2.md`) is narrowed by calling
//! [`TypingGuard::invalidate`] on clicks and focus events. It is not closed:
//! an application may move the focus without telling anyone.

/// What the UI Automation probe found at the keyboard focus.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum FocusKind {
    /// A place where characters are typed (edit box, password box, editable
    /// combo box, writable rich-text document).
    Text,
    /// Something that is positively not a text field.
    NotText,
    /// The probe failed, found no focused element, or could not tell.
    #[default]
    Unknown,
}

/// Why scroll keys are currently being passed through.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PauseReason {
    /// A text field has the focus.
    Typing,
    /// Caxi could not (yet) tell whether a text field has the focus.
    Unidentified,
}

/// A probe that has been running longer than this is treated as hung.
pub const PROBE_HUNG_MS: u64 = 1_500;
/// A `NotText` answer older than this is no longer trusted (polling normally
/// refreshes it every 500 ms).
pub const RESULT_STALE_MS: u64 = 3_000;
/// The hook stops swallowing keys if the engine thread has not shown signs of
/// life for this long (see [`watchdog_expired`]).
pub const WATCHDOG_MS: u64 = 3_000;

/// Tracks what is known about the focus during one scroll-mode session.
#[derive(Debug, Clone)]
pub struct TypingGuard {
    enabled: bool,
    last: FocusKind,
    last_at: Option<u64>,
    inflight_since: Option<u64>,
}

impl TypingGuard {
    /// `enabled` is the `pass_through_in_text_fields` setting. A new guard
    /// knows nothing, so with the protection on it starts paused.
    pub fn new(enabled: bool) -> Self {
        Self {
            enabled,
            last: FocusKind::Unknown,
            last_at: None,
            inflight_since: None,
        }
    }

    /// The setting changed. Turning the protection on forgets old answers, so
    /// that it starts from "unknown" instead of from a stale "not text".
    pub fn set_enabled(&mut self, enabled: bool) {
        if enabled && !self.enabled {
            self.last = FocusKind::Unknown;
            self.last_at = None;
        }
        self.enabled = enabled;
    }

    pub fn enabled(&self) -> bool {
        self.enabled
    }

    /// A probe that checks the focus was launched.
    pub fn probe_started(&mut self, now_ms: u64) {
        self.inflight_since = Some(now_ms);
    }

    /// The probe launched last has answered.
    pub fn probe_finished(&mut self, kind: FocusKind, now_ms: u64) {
        self.inflight_since = None;
        self.last = kind;
        self.last_at = Some(now_ms);
    }

    /// The focus may have moved: what was known no longer holds.
    pub fn invalidate(&mut self) {
        self.inflight_since = None;
        self.last = FocusKind::Unknown;
        self.last_at = None;
    }

    /// Why keys must pass through right now, or `None` if scroll keys may be
    /// swallowed.
    pub fn pause_reason(&self, now_ms: u64) -> Option<PauseReason> {
        if !self.enabled {
            return None;
        }
        if self.last == FocusKind::Text {
            // Typing is only ever *confirmed* by a probe. Once confirmed it
            // lasts until a fresh probe says otherwise, even if stale.
            return Some(PauseReason::Typing);
        }
        if self.last == FocusKind::Unknown {
            return Some(PauseReason::Unidentified);
        }
        // Last answer: NotText. Trust it only while it is fresh and no probe
        // is hanging.
        let fresh = self
            .last_at
            .is_some_and(|t| now_ms.saturating_sub(t) <= RESULT_STALE_MS);
        let hung = self
            .inflight_since
            .is_some_and(|t| now_ms.saturating_sub(t) > PROBE_HUNG_MS);
        if fresh && !hung {
            None
        } else {
            Some(PauseReason::Unidentified)
        }
    }
}

/// A key-down this long after the previous one of the same key is a new press,
/// not an auto-repeat: its release was missed (lock screen, UAC prompt).
pub const REPEAT_GAP_MS: u64 = 1_500;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Fate {
    Up,
    Delivered,
    Swallowed(u8),
}

/// One physical key, from press to release, as seen by the keyboard hook.
///
/// The first key-down decides whether the application or Caxi owns the press;
/// auto-repeats and the release follow that decision even if the pause changes
/// meanwhile. So the application never gets a release without a press, or a
/// press without a release (a stuck key).
#[derive(Debug, Clone, Copy)]
pub struct KeyPress {
    fate: Fate,
    last_down_ms: u64,
}

impl KeyPress {
    pub const UP: Self = Self {
        fate: Fate::Up,
        last_down_ms: 0,
    };

    /// A key already held when the hook was installed.
    pub fn held_by_application(now_ms: u64) -> Self {
        Self {
            fate: Fate::Delivered,
            last_down_ms: now_ms,
        }
    }

    /// Whether a key-down now would be an auto-repeat of the current press.
    pub fn is_repeat(&self, now_ms: u64) -> bool {
        self.fate != Fate::Up && now_ms.saturating_sub(self.last_down_ms) <= REPEAT_GAP_MS
    }

    /// Whether the current press was swallowed.
    pub fn is_swallowed(&self) -> bool {
        matches!(self.fate, Fate::Swallowed(_))
    }

    /// Key-down or auto-repeat. `decide` is asked only for a new press and
    /// returns `Some(code)` to swallow it. Returns the code if swallowed.
    pub fn down(&mut self, now_ms: u64, decide: impl FnOnce() -> Option<u8>) -> Option<u8> {
        if !self.is_repeat(now_ms) {
            self.fate = decide().map_or(Fate::Delivered, Fate::Swallowed);
        }
        self.last_down_ms = now_ms;
        match self.fate {
            Fate::Swallowed(code) => Some(code),
            _ => None,
        }
    }

    /// Key release. `Some(code)` if it must be swallowed.
    pub fn up(&mut self) -> Option<u8> {
        match std::mem::replace(&mut self.fate, Fate::Up) {
            Fate::Swallowed(code) => Some(code),
            _ => None,
        }
    }
}

/// UI Automation control types that matter for typing protection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FocusControl {
    Edit,
    Document,
    ComboBox,
    Other,
}

/// What one UI Automation pattern says about writing into an element.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Writability {
    Writable,
    ReadOnly,
    /// The pattern is there but did not answer.
    Unclear,
    /// The element does not have the pattern.
    NotExposed,
}

/// Classifies the focused element. `text` (the `TextPattern` answer) is only
/// asked for a document that has no `ValuePattern`.
pub fn classify_focus(
    control: FocusControl,
    value: Writability,
    text: impl FnOnce() -> Writability,
) -> FocusKind {
    let answer = match control {
        FocusControl::Edit => return FocusKind::Text,
        FocusControl::Other => return FocusKind::NotText,
        FocusControl::Document if value == Writability::NotExposed => text(),
        FocusControl::Document | FocusControl::ComboBox => value,
    };
    match answer {
        Writability::Writable => FocusKind::Text,
        Writability::Unclear => FocusKind::Unknown,
        Writability::ReadOnly | Writability::NotExposed => FocusKind::NotText,
    }
}

/// True when the engine thread has not signalled for longer than
/// [`WATCHDOG_MS`]. Both values are milliseconds on the same clock.
pub fn watchdog_expired(now_ms: u64, last_heartbeat_ms: u64) -> bool {
    now_ms.saturating_sub(last_heartbeat_ms) > WATCHDOG_MS
}

/// Everything the keyboard hook knows when a bound scroll key goes down.
#[derive(Debug, Clone, Copy)]
pub struct ScrollKeyContext {
    /// Ctrl, Alt, Shift or Win is held (a shortcut of another application).
    pub modified: bool,
    /// The engine asked for pass-through (typing or unknown focus).
    pub pass_through: bool,
    /// A thread exists that will receive the key (otherwise swallowing it
    /// would lose it for nothing).
    pub has_owner: bool,
    /// The engine thread stopped answering (see [`watchdog_expired`]).
    pub stalled: bool,
}

/// Decides whether a *bound* scroll key press is swallowed. The only case
/// where it is, is the one where Caxi is sure it should be.
pub fn should_swallow_scroll_key(c: ScrollKeyContext) -> bool {
    c.has_owner && !c.stalled && !c.modified && !c.pass_through
}

/// Programs in which every single key counts as typing: terminals, code
/// editors, spreadsheets (typing on a cell starts editing it), chat programs
/// with poor accessibility information, the Start menu and Windows search.
/// Deliberately conservative: inside these, single-key
/// shortcuts never act.
const ALWAYS_TYPING: &[&str] = &[
    // terminals
    "windowsterminal.exe",
    "wt.exe",
    "openconsole.exe",
    "conhost.exe",
    "cmd.exe",
    "powershell.exe",
    "pwsh.exe",
    "powershell_ise.exe",
    "mintty.exe",
    "bash.exe",
    "git-bash.exe",
    "putty.exe",
    "alacritty.exe",
    "wezterm-gui.exe",
    "conemu64.exe",
    "conemu.exe",
    "tabby.exe",
    "hyper.exe",
    // editors and IDEs
    "code.exe",
    "code - insiders.exe",
    "cursor.exe",
    "windsurf.exe",
    "devenv.exe",
    "idea64.exe",
    "pycharm64.exe",
    "webstorm64.exe",
    "clion64.exe",
    "rider64.exe",
    "goland64.exe",
    "phpstorm64.exe",
    "rustrover64.exe",
    "studio64.exe",
    "sublime_text.exe",
    "notepad++.exe",
    "zed.exe",
    // spreadsheets
    "excel.exe",
    // chat: poor accessibility information, or typing anywhere goes into the
    // message box
    "telegram.exe",
    "steamwebhelper.exe",
    "discord.exe",
    "whatsapp.exe",
    "whatsapp.root.exe",
    "slack.exe",
    "ms-teams.exe",
    // search as you type
    "startmenuexperiencehost.exe",
    "searchhost.exe",
    "searchapp.exe",
    "searchui.exe",
];

/// Terminals ask for passwords without saying so: single keys never act in
/// them, not even in the "always active" mode.
const TERMINALS: &[&str] = &[
    "windowsterminal.exe",
    "wt.exe",
    "openconsole.exe",
    "conhost.exe",
    "cmd.exe",
    "powershell.exe",
    "pwsh.exe",
    "mintty.exe",
    "bash.exe",
    "git-bash.exe",
    "putty.exe",
    "alacritty.exe",
    "wezterm-gui.exe",
    "conemu64.exe",
    "conemu.exe",
    "tabby.exe",
    "hyper.exe",
];

/// Whether this program or window may be reading a password unannounced.
pub fn secure_context(exe: &str, window_class: &str) -> bool {
    TERMINALS.contains(&exe.to_ascii_lowercase().as_str())
        || CONSOLE_CLASSES.contains(&window_class.to_ascii_lowercase().as_str())
}

/// Window classes of consoles, whatever program owns them.
const CONSOLE_CLASSES: &[&str] = &[
    "consolewindowclass",
    "cascadia_hosting_window_class",
    "virtualconsoleclass",
    "mintty",
];

/// Whether single keys must be left alone for this program or window.
pub fn always_typing(exe: &str, window_class: &str) -> bool {
    let exe = exe.to_ascii_lowercase();
    let class = window_class.to_ascii_lowercase();
    ALWAYS_TYPING.contains(&exe.as_str()) || CONSOLE_CLASSES.contains(&class.as_str())
}

/// What the probe learned about the focused element, beyond its control type.
#[derive(Debug, Clone, Copy)]
pub struct FocusDetails {
    pub control: FocusControl,
    pub value: Writability,
    pub text: Writability,
    /// The element has the `TextEdit` pattern (it composes text).
    pub text_edit: bool,
    /// A custom control, group, data cell or plain text: the types web pages
    /// and custom editors use for hand-made input areas.
    pub may_be_custom_editor: bool,
    /// A bare window or pane, which is what a program with no accessibility
    /// tree reports.
    pub opaque: bool,
    /// The window is the desktop or the taskbar.
    pub shell: bool,
}

/// The classification used for single-key shortcuts. It is stricter than
/// [`classify_focus`]: "not text" must be a positive finding.
pub fn classify_single_focus(d: FocusDetails) -> FocusKind {
    let writable = d.value == Writability::Writable || d.text == Writability::Writable;
    // Chromium offers `TextEdit` on the root of every web page, so the
    // pattern alone does not mean that something can be typed there. An
    // element that says it is read-only is believed.
    let read_only =
        !writable && (d.value == Writability::ReadOnly || d.text == Writability::ReadOnly);
    let writable_document = d.control == FocusControl::Document && writable;
    if (d.text_edit && !read_only) || writable_document || (d.may_be_custom_editor && writable) {
        return FocusKind::Text;
    }
    if d.shell {
        return FocusKind::NotText;
    }
    if d.opaque {
        return FocusKind::Unknown;
    }
    let unclear = d.value == Writability::Unclear || d.text == Writability::Unclear;
    if d.may_be_custom_editor && unclear {
        return FocusKind::Unknown;
    }
    classify_focus(d.control, d.value, || d.text)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn web(control: FocusControl, value: Writability, text: Writability) -> FocusKind {
        classify_single_focus(FocusDetails {
            control,
            value,
            text,
            text_edit: true,
            may_be_custom_editor: false,
            opaque: false,
            shell: false,
        })
    }

    #[test]
    fn a_read_only_web_page_is_not_a_text_field() {
        // Regression (2.0.7): every Chrome and Edge page counted as typing.
        use FocusControl::Document;
        use Writability::*;
        assert_eq!(web(Document, ReadOnly, ReadOnly), FocusKind::NotText);
        // A page that contains inputs answers "mixed", read as Unclear.
        assert_eq!(web(Document, ReadOnly, Unclear), FocusKind::NotText);
        assert_eq!(web(Document, Writable, Writable), FocusKind::Text);
        assert_eq!(web(Document, ReadOnly, Writable), FocusKind::Text);
        assert_eq!(web(Document, Unclear, Unclear), FocusKind::Text);
        assert_eq!(web(FocusControl::Edit, ReadOnly, ReadOnly), FocusKind::Text);
    }

    const ON: bool = true;

    #[test]
    fn a_new_session_starts_paused_when_protection_is_on() {
        // Regression (F-01): the session used to start with "not typing", so
        // keys were swallowed before the first probe answered.
        let g = TypingGuard::new(ON);
        assert_eq!(g.pause_reason(0), Some(PauseReason::Unidentified));
    }

    #[test]
    fn a_new_session_never_pauses_when_protection_is_off() {
        let g = TypingGuard::new(false);
        assert_eq!(g.pause_reason(0), None);
        assert_eq!(g.pause_reason(1_000_000), None);
    }

    #[test]
    fn scrolling_starts_only_after_a_confirmed_not_text_answer() {
        let mut g = TypingGuard::new(ON);
        g.probe_started(0);
        assert!(g.pause_reason(50).is_some(), "probe still running");
        g.probe_finished(FocusKind::NotText, 60);
        assert_eq!(g.pause_reason(61), None);
    }

    #[test]
    fn a_text_field_pauses_and_leaving_it_resumes() {
        let mut g = TypingGuard::new(ON);
        g.probe_finished(FocusKind::Text, 10);
        assert_eq!(g.pause_reason(11), Some(PauseReason::Typing));
        g.probe_finished(FocusKind::NotText, 510);
        assert_eq!(g.pause_reason(511), None);
    }

    #[test]
    fn a_failed_probe_means_unknown_which_means_pass_through() {
        // Regression (F-02): an UI Automation error used to read as "not typing".
        let mut g = TypingGuard::new(ON);
        g.probe_finished(FocusKind::NotText, 10);
        g.probe_finished(FocusKind::Unknown, 510);
        assert_eq!(g.pause_reason(511), Some(PauseReason::Unidentified));
    }

    #[test]
    fn an_old_not_text_answer_is_not_trusted() {
        let mut g = TypingGuard::new(ON);
        g.probe_finished(FocusKind::NotText, 0);
        assert_eq!(g.pause_reason(RESULT_STALE_MS), None);
        assert_eq!(
            g.pause_reason(RESULT_STALE_MS + 1),
            Some(PauseReason::Unidentified)
        );
    }

    #[test]
    fn a_hung_probe_stops_trusting_the_last_answer() {
        // Regression (F-02): a probe that never returned left the state frozen.
        let mut g = TypingGuard::new(ON);
        g.probe_finished(FocusKind::NotText, 0);
        g.probe_started(1_000);
        assert_eq!(g.pause_reason(1_000 + PROBE_HUNG_MS), None);
        assert_eq!(
            g.pause_reason(1_000 + PROBE_HUNG_MS + 1),
            Some(PauseReason::Unidentified)
        );
        g.probe_finished(FocusKind::NotText, 2_700);
        assert_eq!(g.pause_reason(2_701), None);
    }

    #[test]
    fn enabling_the_protection_mid_session_starts_from_unknown() {
        let mut g = TypingGuard::new(false);
        g.probe_finished(FocusKind::NotText, 0);
        g.set_enabled(true);
        assert_eq!(g.pause_reason(1), Some(PauseReason::Unidentified));
    }

    #[test]
    fn disabling_the_protection_mid_session_clears_a_pause() {
        // Regression (F-05): the pause used to stay stuck once polling stopped.
        let mut g = TypingGuard::new(ON);
        g.probe_finished(FocusKind::Text, 0);
        assert!(g.pause_reason(1).is_some());
        g.set_enabled(false);
        assert_eq!(g.pause_reason(2), None);
    }

    #[test]
    fn time_going_backwards_does_not_panic() {
        let mut g = TypingGuard::new(ON);
        g.probe_finished(FocusKind::NotText, 1_000);
        g.probe_started(1_000);
        assert_eq!(g.pause_reason(0), None);
        assert!(!watchdog_expired(0, 1_000));
    }

    fn ctx() -> ScrollKeyContext {
        ScrollKeyContext {
            modified: false,
            pass_through: false,
            has_owner: true,
            stalled: false,
        }
    }

    #[test]
    fn a_plain_bound_key_is_swallowed_only_when_everything_is_certain() {
        assert!(should_swallow_scroll_key(ctx()));
        assert!(!should_swallow_scroll_key(ScrollKeyContext {
            pass_through: true,
            ..ctx()
        }));
        assert!(!should_swallow_scroll_key(ScrollKeyContext {
            modified: true,
            ..ctx()
        }));
        assert!(!should_swallow_scroll_key(ScrollKeyContext {
            has_owner: false,
            ..ctx()
        }));
        assert!(!should_swallow_scroll_key(ScrollKeyContext {
            stalled: true,
            ..ctx()
        }));
    }

    #[test]
    fn keys_pass_between_session_start_and_first_answer() {
        // End-to-end shape of the F-01 scenario, with the decision the hook makes.
        let mut g = TypingGuard::new(ON);
        let pass = |g: &TypingGuard, t| g.pause_reason(t).is_some();
        g.probe_started(0);
        // The user types "hello" right after the toggle: nothing is swallowed.
        for t in [5, 20, 40] {
            assert!(!should_swallow_scroll_key(ScrollKeyContext {
                pass_through: pass(&g, t),
                ..ctx()
            }));
        }
        g.probe_finished(FocusKind::NotText, 60);
        assert!(should_swallow_scroll_key(ScrollKeyContext {
            pass_through: pass(&g, 61),
            ..ctx()
        }));
    }

    #[test]
    fn watchdog_expires_only_after_the_limit() {
        assert!(!watchdog_expired(WATCHDOG_MS, 0));
        assert!(watchdog_expired(WATCHDOG_MS + 1, 0));
    }

    #[test]
    fn a_swallowed_press_stays_swallowed_when_the_pause_starts() {
        let mut k = KeyPress::UP;
        assert_eq!(k.down(0, || Some(1)), Some(1));
        // Auto-repeat after a text field took the focus (or Shift was added).
        assert_eq!(k.down(500, || None), Some(1));
        assert_eq!(k.up(), Some(1));
    }

    #[test]
    fn a_delivered_press_is_never_taken_over() {
        // Regression: the app got the press, then lost the release (stuck key).
        let mut k = KeyPress::UP;
        assert_eq!(k.down(0, || None), None);
        assert_eq!(k.down(500, || Some(1)), None);
        assert_eq!(k.up(), None);
        assert_eq!(k.down(600, || Some(1)), Some(1));
    }

    #[test]
    fn a_key_held_before_the_hook_keeps_going_to_the_application() {
        let mut k = KeyPress::held_by_application(100);
        assert_eq!(k.down(600, || Some(1)), None);
        assert_eq!(k.up(), None);
    }

    #[test]
    fn a_missed_release_does_not_swallow_a_later_press() {
        let mut k = KeyPress::UP;
        k.down(0, || Some(1));
        assert_eq!(k.down(REPEAT_GAP_MS + 1, || None), None);
        assert_eq!(k.up(), None);
    }

    #[test]
    fn documents_without_a_value_pattern_are_checked_by_their_text() {
        use FocusControl::Document;
        use Writability::*;
        let kind = |text| classify_focus(Document, NotExposed, || text);
        assert_eq!(kind(Writable), FocusKind::Text);
        assert_eq!(kind(Unclear), FocusKind::Unknown);
        assert_eq!(kind(ReadOnly), FocusKind::NotText);
        assert_eq!(kind(NotExposed), FocusKind::NotText);
    }

    #[test]
    fn edit_and_combo_classification() {
        use Writability::*;
        let kind = |c, v| classify_focus(c, v, || unreachable!());
        assert_eq!(kind(FocusControl::Edit, ReadOnly), FocusKind::Text);
        assert_eq!(kind(FocusControl::ComboBox, Writable), FocusKind::Text);
        assert_eq!(kind(FocusControl::ComboBox, Unclear), FocusKind::Unknown);
        assert_eq!(kind(FocusControl::ComboBox, NotExposed), FocusKind::NotText);
        assert_eq!(kind(FocusControl::Other, Writable), FocusKind::NotText);
    }

    fn details(control: FocusControl) -> FocusDetails {
        FocusDetails {
            control,
            value: Writability::NotExposed,
            text: Writability::NotExposed,
            text_edit: false,
            may_be_custom_editor: false,
            opaque: false,
            shell: false,
        }
    }

    #[test]
    fn single_keys_treat_edits_passwords_and_custom_editors_as_text() {
        // A password box is an Edit control; its content is never read.
        assert_eq!(
            classify_single_focus(details(FocusControl::Edit)),
            FocusKind::Text
        );
        let mut div = details(FocusControl::Other);
        div.may_be_custom_editor = true;
        div.text = Writability::Writable;
        assert_eq!(classify_single_focus(div), FocusKind::Text);
        let mut composing = details(FocusControl::Other);
        composing.text_edit = true;
        assert_eq!(classify_single_focus(composing), FocusKind::Text);
    }

    #[test]
    fn single_keys_need_a_positive_not_text_answer() {
        assert_eq!(
            classify_single_focus(details(FocusControl::Other)),
            FocusKind::NotText
        );
        let mut page = details(FocusControl::Document);
        page.value = Writability::ReadOnly;
        assert_eq!(classify_single_focus(page), FocusKind::NotText);
        let mut pane = details(FocusControl::Other);
        pane.opaque = true;
        assert_eq!(classify_single_focus(pane), FocusKind::Unknown);
        pane.shell = true;
        assert_eq!(classify_single_focus(pane), FocusKind::NotText);
        let mut custom = details(FocusControl::Other);
        custom.may_be_custom_editor = true;
        custom.value = Writability::Unclear;
        assert_eq!(classify_single_focus(custom), FocusKind::Unknown);
    }

    #[test]
    fn terminals_editors_and_search_are_always_typing() {
        for exe in [
            "WindowsTerminal.exe",
            "Code.exe",
            "pwsh.exe",
            "EXCEL.EXE",
            "SearchHost.exe",
        ] {
            assert!(always_typing(exe, ""), "{exe}");
        }
        assert!(always_typing("x.exe", "ConsoleWindowClass"));
        assert!(!always_typing("chrome.exe", "Chrome_WidgetWin_1"));
    }

    #[test]
    fn invalidating_the_guard_pauses_scroll_keys() {
        let mut g = TypingGuard::new(true);
        g.probe_finished(FocusKind::NotText, 100);
        assert_eq!(g.pause_reason(110), None);
        g.invalidate();
        assert_eq!(g.pause_reason(120), Some(PauseReason::Unidentified));
    }
}
