//! Pure policy for the Windows shell surfaces (Start menu, Search): which
//! processes host them, how long to keep looking for them after a taskbar item
//! opened one, and when an open hint session should refresh itself.
//!
//! The Windows crate does the actual window and UI Automation work; the rules
//! live here so they run (and are tested) on every platform.

use crate::element::fingerprint_eq;

/// Executables that host the Start menu and the search flyout.
pub const START_HOST_EXES: &[&str] = &[
    "startmenuexperiencehost.exe",
    "searchhost.exe",
    "searchapp.exe",
];

/// True for the processes that draw the Start menu / search UI.
pub fn is_start_host_exe(exe: &str) -> bool {
    let e = exe.trim().to_ascii_lowercase();
    START_HOST_EXES.contains(&e.as_str())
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
