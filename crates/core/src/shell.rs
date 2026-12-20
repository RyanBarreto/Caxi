//! Pure policy for the Windows shell surfaces (Start menu, Search): which
//! processes host them, how long to keep looking for them after a taskbar item
//! opened one, and when an open hint session should refresh itself.
//!
//! The Windows crate does the actual window and UI Automation work; the rules
//! live here so they run (and are tested) on every platform.

use crate::element::{fingerprint_eq, Rect};

/// Executables that host the Start menu and the search flyout.
///
/// * `startmenuexperiencehost.exe`: Start menu (Windows 10 and 11).
/// * `searchapp.exe`: Search / Cortana pane (Windows 10 2004 and later).
/// * `searchui.exe`: Search / Cortana pane (Windows 10 1903 and 1909).
/// * `searchhost.exe`: Search pane (Windows 11).
///
/// A process on this list is only a *candidate*: see [`choose_surfaces`], which
/// also looks at what is really on screen, its size and its place in the
/// z-order before anything is treated as the open menu.
pub const START_HOST_EXES: &[&str] = &[
    "startmenuexperiencehost.exe",
    "searchhost.exe",
    "searchapp.exe",
    "searchui.exe",
];

/// True for the processes that draw the Start menu / search UI.
pub fn is_start_host_exe(exe: &str) -> bool {
    let e = exe.trim().to_ascii_lowercase();
    START_HOST_EXES.contains(&e.as_str())
}

/// What a shell surface is, judging by the process that draws it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SurfaceKind {
    Start,
    Search,
}

/// `None` for processes that are not Start / Search hosts.
pub fn surface_kind(exe: &str) -> Option<SurfaceKind> {
    match exe.trim().to_ascii_lowercase().as_str() {
        "startmenuexperiencehost.exe" => Some(SurfaceKind::Start),
        "searchhost.exe" | "searchapp.exe" | "searchui.exe" => Some(SurfaceKind::Search),
        _ => None,
    }
}

/// Smallest side, in pixels, of a window that can be a menu. Hosts own many
/// tiny helper windows (input, message sinks) that must never be scanned.
pub const MIN_SURFACE_SIDE: i32 = 24;

/// Window classes of the host processes that are plumbing, not user interface.
const IGNORED_SURFACE_CLASSES: &[&str] = &[
    "MSCTFIME UI",
    "IME",
    "Default IME",
    "GDI+ Hook Window Class",
    "tooltips_class32",
    "CiceroUIWndFrame",
];

/// A top-level window of a Start / Search host process that is on screen
/// (visible, not cloaked), as seen by one pass over the window list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SurfaceCandidate {
    pub id: isize,
    pub exe: String,
    pub class: String,
    pub rect: Rect,
    /// Position in the top-level window list; smaller is higher in the z-order.
    pub z: usize,
}

/// The window that has the keyboard focus, as seen by the same pass.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ForegroundInfo {
    /// Top-level window (`None` when there is no focus, e.g. while a menu opens).
    pub id: Option<isize>,
    pub exe: String,
    pub class: String,
    /// Its z-order position, when it was found in the list.
    pub z: Option<usize>,
}

/// Plumbing windows and slivers are not menus.
pub fn is_plausible_surface(c: &SurfaceCandidate) -> bool {
    surface_kind(&c.exe).is_some()
        && c.rect.width() >= MIN_SURFACE_SIDE
        && c.rect.height() >= MIN_SURFACE_SIDE
        && !IGNORED_SURFACE_CLASSES.contains(&c.class.as_str())
}

/// Windows that belong to the shell (taskbar and flyouts), whose focus moving
/// around says nothing about the user leaving the Start menu.
pub fn is_shell_foreground(fg: &ForegroundInfo) -> bool {
    const SHELL: &[&str] = &[
        "startmenuexperiencehost.exe",
        "searchhost.exe",
        "searchapp.exe",
        "searchui.exe",
        "shellexperiencehost.exe",
        "shellhost.exe",
        "lockapp.exe",
    ];
    const CLASSES: &[&str] = &[
        "Shell_TrayWnd",
        "Shell_SecondaryTrayWnd",
        "NotifyIconOverflowWindow",
        "TopLevelWindowForOverflowXamlIsland",
    ];
    SHELL.contains(&fg.exe.trim().to_ascii_lowercase().as_str())
        || CLASSES.contains(&fg.class.as_str())
}

/// Which windows are "the Start menu / Search" right now.
///
/// The focus window alone is not a reliable answer: while Start is opening
/// (or after a click on the taskbar button) the focus can be on the taskbar, on
/// nothing, or on another process. So the decision looks at what is on screen:
///
/// 1. Only plausible windows of the host processes count (size, class).
/// 2. They count as *open and in front* when the focus is on one of them, on
///    nothing, or on the shell (taskbar, flyouts); or, when the focus is on an
///    ordinary window, when a menu window sits above it in the z-order. A
///    stale uncloaked window below the focused application is ignored.
/// 3. When both Start and Search are up, only the kind on top is kept (the
///    other one is covered), together with the pop-ups of that same process.
///
/// The result is ordered: the focused window first, then top to bottom.
pub fn choose_surfaces(candidates: &[SurfaceCandidate], fg: &ForegroundInfo) -> Vec<isize> {
    let mut plausible: Vec<&SurfaceCandidate> = candidates
        .iter()
        .filter(|c| is_plausible_surface(c))
        .collect();
    if plausible.is_empty() {
        return Vec::new();
    }
    let fg_is_candidate = fg.id.is_some_and(|id| plausible.iter().any(|c| c.id == id));
    let in_front = fg_is_candidate
        || fg.id.is_none()
        || is_shell_foreground(fg)
        || match fg.z {
            Some(fz) => plausible.iter().any(|c| c.z < fz),
            None => false,
        };
    if !in_front {
        return Vec::new();
    }
    plausible.sort_by_key(|c| c.z);

    // Start and Search both up: keep the kind that is on top.
    let top_kind = fg
        .id
        .and_then(|id| plausible.iter().find(|c| c.id == id))
        .or_else(|| plausible.first())
        .and_then(|c| surface_kind(&c.exe));
    let kinds_present = |k: SurfaceKind| plausible.iter().any(|c| surface_kind(&c.exe) == Some(k));
    if kinds_present(SurfaceKind::Start) && kinds_present(SurfaceKind::Search) {
        plausible.retain(|c| surface_kind(&c.exe) == top_kind);
    }

    let mut out: Vec<isize> = Vec::with_capacity(plausible.len());
    if let Some(id) = fg.id.filter(|id| plausible.iter().any(|c| c.id == *id)) {
        out.push(id);
    }
    for c in plausible {
        if !out.contains(&c.id) {
            out.push(c.id);
        }
    }
    out
}

/// Looks for the content of a surface again while its accessibility tree fills
/// up. The first query to a XAML host can find almost nothing (the tree is
/// built on demand), so a scan that found too few elements is repeated a few
/// times, with a bounded total wait. Unlike [`FollowUp`] (which waits for a
/// flyout to appear) this runs inside one scan, so it also serves a menu the
/// user opened by hand.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Settle {
    attempt: u8,
}

impl Settle {
    /// Delays before each repeat, in milliseconds (about 2.7 s in total).
    pub const DELAYS_MS: [u64; 6] = [120, 200, 300, 450, 600, 1000];
    /// A surface with fewer elements than this is treated as "still loading".
    pub const MIN_ITEMS: usize = 4;

    pub fn new() -> Self {
        Self::default()
    }

    /// Delay before the next look when `found` elements is too few, else `None`.
    pub fn next_delay_ms(&mut self, found: usize) -> Option<u64> {
        if found >= Self::MIN_ITEMS {
            return None;
        }
        let d = Self::DELAYS_MS.get(usize::from(self.attempt)).copied()?;
        self.attempt += 1;
        Some(d)
    }

    pub fn attempts(&self) -> u8 {
        self.attempt
    }
}

/// Whether the focus moving to `fg` means the user left a live Start/Search
/// session. Pop-ups and the taskbar take the focus from the menu without the
/// menu being closed; only an ordinary window (or a different, unrelated
/// process) counts as leaving.
pub fn focus_left_menu(
    fg: &ForegroundInfo,
    session_target: Option<isize>,
    surfaces: &[isize],
) -> bool {
    let Some(id) = fg.id else {
        return false; // nobody has the focus for a moment while menus open or close
    };
    if Some(id) == session_target || surfaces.contains(&id) {
        return false;
    }
    !is_shell_foreground(fg)
}

/// After a taskbar item was activated, the flyout it opens may need a while
/// before it is on screen and before its accessibility tree is populated (the
/// first time Start opens it can take well over a second). So instead of one
/// look at a fixed delay, Caxi looks again a few times.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FollowUp {
    attempt: u8,
}

impl FollowUp {
    /// Delays before each look, in milliseconds (about 3.7 s in total).
    pub const DELAYS_MS: [u64; 6] = [350, 400, 500, 650, 800, 1000];
    /// A look that finds fewer elements than this is treated as "not ready".
    pub const MIN_ITEMS: usize = 2;

    pub fn new() -> Self {
        Self::default()
    }

    /// Looks already made.
    pub fn attempts(&self) -> u8 {
        self.attempt
    }

    pub fn exhausted(&self) -> bool {
        usize::from(self.attempt) >= Self::DELAYS_MS.len()
    }

    /// Delay before the next look, or `None` when it is time to give up.
    pub fn next_delay_ms(&mut self) -> Option<u64> {
        let d = Self::DELAYS_MS.get(usize::from(self.attempt)).copied()?;
        self.attempt += 1;
        Some(d)
    }

    /// Whether a look that found `found` elements should be repeated.
    pub fn should_retry(&self, found: usize) -> bool {
        found < Self::MIN_ITEMS && !self.exhausted()
    }
}

/// Decides when labels over a live surface (Start menu) are re-read.
///
/// The menu changes while it is open: a folder expands, the power menu opens,
/// search results arrive, the list scrolls. A re-scan runs on a worker thread;
/// its result replaces the labels only if the content really changed and the
/// user is not in the middle of typing a label.
#[derive(Debug, Clone)]
pub struct LiveRefresh {
    fingerprint: u64,
    last_ms: u64,
    inflight: bool,
}

impl LiveRefresh {
    /// Minimum time between two re-scans.
    pub const INTERVAL_MS: u64 = 700;

    pub fn new(fingerprint: u64, now_ms: u64) -> Self {
        Self {
            fingerprint,
            last_ms: now_ms,
            inflight: false,
        }
    }

    /// Time for another look? Never while one is running, and never while the
    /// user has typed part of a label (the labels must not move under them).
    pub fn due(&self, now_ms: u64, typed_is_empty: bool) -> bool {
        typed_is_empty && !self.inflight && now_ms.saturating_sub(self.last_ms) >= Self::INTERVAL_MS
    }

    pub fn started(&mut self, now_ms: u64) {
        self.inflight = true;
        self.last_ms = now_ms;
    }

    pub fn inflight(&self) -> bool {
        self.inflight
    }

    /// A re-scan came back. Returns `true` when the labels must be rebuilt.
    pub fn finished(&mut self, fingerprint: u64, now_ms: u64) -> bool {
        self.inflight = false;
        self.last_ms = now_ms;
        let changed = !fingerprint_eq(self.fingerprint, fingerprint);
        self.fingerprint = fingerprint;
        changed
    }

    /// The re-scan failed or was discarded.
    pub fn failed(&mut self, now_ms: u64) {
        self.inflight = false;
        self.last_ms = now_ms;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cand(id: isize, exe: &str, class: &str, z: usize) -> SurfaceCandidate {
        SurfaceCandidate {
            id,
            exe: exe.into(),
            class: class.into(),
            rect: Rect::new(0, 400, 650, 1040),
            z,
        }
    }

    fn fg(id: Option<isize>, exe: &str, class: &str, z: Option<usize>) -> ForegroundInfo {
        ForegroundInfo {
            id,
            exe: exe.into(),
            class: class.into(),
            z,
        }
    }

    const CORE: &str = "Windows.UI.Core.CoreWindow";

    #[test]
    fn searchui_is_a_search_host_but_other_shell_processes_are_not_surfaces() {
        assert!(is_start_host_exe("SearchUI.exe"));
        assert_eq!(surface_kind("SearchUI.exe"), Some(SurfaceKind::Search));
        assert_eq!(
            surface_kind("StartMenuExperienceHost.exe"),
            Some(SurfaceKind::Start)
        );
        for e in [
            "ShellExperienceHost.exe",
            "explorer.exe",
            "ApplicationFrameHost.exe",
            "",
        ] {
            assert_eq!(surface_kind(e), None, "{e}");
        }
    }

    #[test]
    fn start_is_found_when_the_focus_is_on_another_process() {
        // The menu is open and on top, but GetForegroundWindow says "chrome".
        let c = [cand(10, "startmenuexperiencehost.exe", CORE, 1)];
        let f = fg(Some(99), "chrome.exe", "Chrome_WidgetWin_1", Some(5));
        assert_eq!(choose_surfaces(&c, &f), vec![10]);
    }

    #[test]
    fn a_stale_window_below_the_focused_app_is_not_a_menu() {
        let c = [cand(10, "searchapp.exe", CORE, 30)];
        let f = fg(Some(99), "chrome.exe", "Chrome_WidgetWin_1", Some(2));
        assert!(choose_surfaces(&c, &f).is_empty());
        // Focus window not found in the list: stay conservative.
        let f = fg(Some(99), "chrome.exe", "Chrome_WidgetWin_1", None);
        assert!(choose_surfaces(&c, &f).is_empty());
    }

    #[test]
    fn focus_on_nothing_or_on_the_taskbar_counts_as_menu_open() {
        let c = [cand(10, "startmenuexperiencehost.exe", CORE, 4)];
        assert_eq!(choose_surfaces(&c, &fg(None, "", "", None)), vec![10]);
        let bar = fg(Some(7), "explorer.exe", "Shell_TrayWnd", Some(9));
        assert_eq!(choose_surfaces(&c, &bar), vec![10]);
    }

    #[test]
    fn tiny_helper_windows_and_plumbing_classes_are_ignored() {
        let mut tiny = cand(1, "startmenuexperiencehost.exe", CORE, 1);
        tiny.rect = Rect::new(0, 0, 1, 1);
        let ime = cand(2, "searchapp.exe", "MSCTFIME UI", 2);
        let sliver = SurfaceCandidate {
            rect: Rect::new(0, 0, 640, 3),
            ..cand(3, "searchapp.exe", CORE, 3)
        };
        let f = fg(None, "", "", None);
        assert!(choose_surfaces(&[tiny, ime, sliver], &f).is_empty());
    }

    #[test]
    fn the_focused_surface_comes_first_then_top_to_bottom() {
        let c = [
            cand(1, "startmenuexperiencehost.exe", CORE, 6),
            cand(
                2,
                "startmenuexperiencehost.exe",
                "Xaml_WindowedPopupClass",
                2,
            ),
            cand(3, "startmenuexperiencehost.exe", CORE, 4),
        ];
        let f = fg(Some(3), "startmenuexperiencehost.exe", CORE, Some(4));
        assert_eq!(choose_surfaces(&c, &f), vec![3, 2, 1]);
    }

    #[test]
    fn with_start_and_search_up_only_the_one_on_top_is_kept() {
        let c = [
            cand(1, "startmenuexperiencehost.exe", CORE, 8),
            cand(2, "searchapp.exe", CORE, 3),
        ];
        let f = fg(None, "", "", None);
        assert_eq!(choose_surfaces(&c, &f), vec![2]);
        // And the other way round (power menu pop-up of Start over a stale search).
        let c = [
            cand(
                1,
                "startmenuexperiencehost.exe",
                "Xaml_WindowedPopupClass",
                1,
            ),
            cand(2, "searchapp.exe", CORE, 5),
        ];
        assert_eq!(choose_surfaces(&c, &f), vec![1]);
    }

    #[test]
    fn nothing_open_means_nothing_chosen() {
        let f = fg(Some(5), "explorer.exe", "Progman", Some(3));
        assert!(choose_surfaces(&[], &f).is_empty());
    }

    #[test]
    fn settle_repeats_only_while_the_surface_looks_empty() {
        let mut s = Settle::new();
        assert_eq!(s.next_delay_ms(1), Some(120));
        assert_eq!(s.next_delay_ms(3), Some(200));
        assert_eq!(s.next_delay_ms(Settle::MIN_ITEMS), None, "enough: stop");
        assert_eq!(s.attempts(), 2);
    }

    #[test]
    fn settle_gives_up_after_its_schedule() {
        let mut s = Settle::new();
        let mut total = 0;
        while let Some(d) = s.next_delay_ms(0) {
            total += d;
        }
        assert_eq!(total, Settle::DELAYS_MS.iter().sum::<u64>());
        assert!(total <= 3000, "bounded wait");
        assert_eq!(s.next_delay_ms(0), None);
        assert!(Settle::DELAYS_MS.windows(2).all(|w| w[0] <= w[1]));
    }

    #[test]
    fn focus_moves_inside_the_shell_do_not_end_a_session() {
        let surfaces = [10, 11];
        let tray = fg(Some(7), "explorer.exe", "Shell_TrayWnd", Some(3));
        assert!(!focus_left_menu(&tray, Some(10), &surfaces));
        let popup = fg(Some(11), "startmenuexperiencehost.exe", "X", Some(1));
        assert!(!focus_left_menu(&popup, Some(10), &surfaces));
        assert!(!focus_left_menu(
            &fg(None, "", "", None),
            Some(10),
            &surfaces
        ));
        let other = fg(Some(99), "notepad.exe", "Notepad", Some(2));
        assert!(focus_left_menu(&other, Some(10), &surfaces));
    }

    #[test]
    fn recognises_the_hosts_of_start_and_search() {
        for e in [
            "StartMenuExperienceHost.exe",
            "searchhost.exe",
            " SearchApp.exe ",
        ] {
            assert!(is_start_host_exe(e), "{e}");
        }
        for e in ["explorer.exe", "shellexperiencehost.exe", "", "chrome.exe"] {
            assert!(!is_start_host_exe(e), "{e}");
        }
    }

    #[test]
    fn follow_up_looks_again_until_something_is_found() {
        let mut f = FollowUp::new();
        assert_eq!(f.next_delay_ms(), Some(350));
        assert!(f.should_retry(0), "tree still empty");
        assert!(f.should_retry(1));
        assert!(!f.should_retry(FollowUp::MIN_ITEMS), "enough: use it");
        assert!(!f.should_retry(80));
    }

    #[test]
    fn follow_up_gives_up_after_the_last_delay() {
        let mut f = FollowUp::new();
        let mut total = 0;
        let mut n = 0;
        while let Some(d) = f.next_delay_ms() {
            total += d;
            n += 1;
            assert!(n <= 6);
        }
        assert_eq!(n, FollowUp::DELAYS_MS.len());
        assert_eq!(total, 3700);
        assert!(f.exhausted());
        assert!(!f.should_retry(0), "no more tries");
        assert_eq!(f.next_delay_ms(), None);
        assert_eq!(f.attempts(), 6);
    }

    #[test]
    fn delays_never_shrink() {
        assert!(FollowUp::DELAYS_MS.windows(2).all(|w| w[0] <= w[1]));
    }

    #[test]
    fn refresh_waits_for_the_interval() {
        let r = LiveRefresh::new(1, 1000);
        assert!(!r.due(1000, true));
        assert!(!r.due(1000 + LiveRefresh::INTERVAL_MS - 1, true));
        assert!(r.due(1000 + LiveRefresh::INTERVAL_MS, true));
    }

    #[test]
    fn refresh_never_runs_while_the_user_is_typing_or_one_is_running() {
        let mut r = LiveRefresh::new(1, 0);
        assert!(!r.due(5000, false), "partial label typed");
        assert!(r.due(5000, true));
        r.started(5000);
        assert!(r.inflight());
        assert!(!r.due(9000, true), "already running");
    }

    #[test]
    fn refresh_reports_only_real_changes() {
        let mut r = LiveRefresh::new(10, 0);
        r.started(1000);
        assert!(!r.finished(10, 1100), "same content: keep labels");
        assert!(!r.inflight());
        r.started(2000);
        assert!(r.finished(11, 2100), "content changed: rebuild");
        r.started(3000);
        assert!(
            !r.finished(11, 3100),
            "and the new content is now the reference"
        );
    }

    #[test]
    fn failed_refresh_backs_off() {
        let mut r = LiveRefresh::new(1, 0);
        r.started(1000);
        r.failed(1200);
        assert!(!r.inflight());
        assert!(!r.due(1200 + LiveRefresh::INTERVAL_MS - 1, true));
        assert!(r.due(1200 + LiveRefresh::INTERVAL_MS, true));
    }
}
