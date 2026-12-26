//! Decides *when* the address of the browser in front has to be read and which
//! answers may still be believed. Pure logic with an explicit clock, so rapid
//! tab and window switches can be tested without Windows.
//!
//! Rules:
//! * a new foreground window forgets the previous site at once;
//! * a title change asks for a new read after a short quiet period;
//! * answers for another window, or older than a newer change, are discarded;
//! * a browser that stops answering loses its site (never keep a stale one).

use crate::profile::SiteInfo;

/// Quiet time after the last title change before reading.
pub const DEBOUNCE_MS: u64 = 150;
/// A title that never stops changing is still read this often.
pub const MAX_WAIT_MS: u64 = 600;
/// Safety read for pages that change their address without changing the title.
pub const RECHECK_MS: u64 = 1000;
/// A read without an answer for this long is abandoned.
pub const TIMEOUT_MS: u64 = 3000;
/// After this many superseded answers in a row the newest one is accepted.
const MAX_DISCARDS: u8 = 2;

/// Identifies one read request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ticket {
    pub window: isize,
    window_epoch: u64,
    change: u64,
    /// Tells a retry apart from the abandoned read it replaces.
    serial: u64,
}

#[derive(Debug, Default)]
pub struct SiteTracker {
    window: isize,
    watching: bool,
    /// Read without waiting (the window was just switched to).
    urgent: bool,
    site: Option<SiteInfo>,
    window_epoch: u64,
    changes: u64,
    first_change: Option<u64>,
    last_change: u64,
    inflight: Option<(Ticket, u64)>,
    last_read: u64,
    discards: u8,
    serial: u64,
}

impl SiteTracker {
    pub fn site(&self) -> Option<&SiteInfo> {
        self.site.as_ref()
    }

    pub fn window(&self) -> isize {
        self.window
    }

    pub fn is_watching(&self) -> bool {
        self.watching
    }

    /// The window in front. `watch` is true only for a browser while there is
    /// an enabled site profile. Returns true if the known site changed.
    pub fn focus(&mut self, window: isize, watch: bool, now: u64) -> bool {
        if window == self.window && watch == self.watching {
            return false;
        }
        self.window = window;
        self.watching = watch;
        self.window_epoch += 1;
        self.inflight = None;
        self.discards = 0;
        self.first_change = None;
        // Read at once: there is nothing to debounce on a window switch.
        self.urgent = watch;
        self.last_change = now;
        self.site.take().is_some()
    }

    /// The watched window's title changed (tab switch, navigation…).
    pub fn title_changed(&mut self, now: u64) {
        if self.watching {
            self.changes += 1;
            self.first_change.get_or_insert(now);
            self.last_change = now;
        }
    }

    fn due_at(&self) -> Option<u64> {
        if !self.watching {
            return None;
        }
        if let Some((_, since)) = self.inflight {
            return Some(since + TIMEOUT_MS);
        }
        if self.urgent {
            return Some(0);
        }
        Some(match self.first_change {
            Some(first) => (self.last_change + DEBOUNCE_MS).min(first + MAX_WAIT_MS),
            None => self.last_read + RECHECK_MS,
        })
    }

    /// Milliseconds until [`SiteTracker::poll`] has something to do.
    pub fn next_wake(&self, now: u64) -> Option<u64> {
        self.due_at().map(|t| t.saturating_sub(now))
    }

    /// `(ticket to read now, site changed)`.
    pub fn poll(&mut self, now: u64) -> (Option<Ticket>, bool) {
        if self.due_at().is_none_or(|t| now < t) {
            return (None, false);
        }
        // Reaching the deadline with a read in flight means it timed out.
        let lost = self.inflight.take().is_some() && self.site.take().is_some();
        self.serial += 1;
        let ticket = Ticket {
            serial: self.serial,
            window: self.window,
            window_epoch: self.window_epoch,
            change: self.changes,
        };
        self.inflight = Some((ticket, now));
        self.urgent = false;
        self.first_change = None;
        (Some(ticket), lost)
    }

    /// An answer arrived. Returns true if the known site changed.
    pub fn finish(&mut self, ticket: Ticket, site: Option<SiteInfo>, now: u64) -> bool {
        if ticket.window_epoch != self.window_epoch || self.inflight.map(|(t, _)| t) != Some(ticket)
        {
            return false; // another window, or an abandoned read
        }
        self.inflight = None;
        self.last_read = now;
        if ticket.change != self.changes && self.discards < MAX_DISCARDS {
            self.discards += 1;
            return false; // the page changed while it was being read
        }
        self.discards = 0;
        let changed = self.site != site;
        self.site = site;
        changed
    }

    /// A read made for another purpose (showing labels) of the same window.
    pub fn observe(&mut self, window: isize, site: Option<SiteInfo>, now: u64) {
        if self.watching && window == self.window {
            self.site = site;
            self.last_read = now;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn site(s: &str) -> Option<SiteInfo> {
        SiteInfo::from_address(s)
    }

    fn read(t: &mut SiteTracker, now: u64) -> Ticket {
        t.poll(now).0.expect("a read is due")
    }

    #[test]
    fn a_new_browser_window_is_read_at_once() {
        let mut t = SiteTracker::default();
        t.focus(1, true, 1000);
        let k = read(&mut t, 1000);
        assert!(t.finish(k, site("youtube.com"), 1010));
        assert_eq!(t.site(), site("youtube.com").as_ref());
    }

    #[test]
    fn switching_window_forgets_the_site_and_drops_late_answers() {
        let mut t = SiteTracker::default();
        t.focus(1, true, 0);
        let k = read(&mut t, 0);
        t.finish(k, site("youtube.com"), 5);
        t.title_changed(10);
        let stale = read(&mut t, 200);
        assert!(t.focus(2, false, 210), "site dropped on switch");
        assert!(!t.finish(stale, site("youtube.com"), 220));
        assert_eq!(t.site(), None);
        assert_eq!(t.next_wake(220), None, "nothing to poll outside a browser");
    }

    #[test]
    fn rapid_switches_never_apply_an_older_answer() {
        let mut t = SiteTracker::default();
        let mut old = Vec::new();
        for (i, w) in [1isize, 2, 1, 2, 1].into_iter().enumerate() {
            let now = i as u64 * 5;
            t.focus(w, true, now);
            old.push(read(&mut t, now));
        }
        let newest = old.pop().unwrap();
        for k in old {
            assert!(!t.finish(k, site("old.example"), 100));
        }
        assert_eq!(t.site(), None);
        assert!(t.finish(newest, site("new.example"), 101));
    }

    #[test]
    fn title_changes_are_debounced_but_cannot_starve() {
        let mut t = SiteTracker::default();
        t.focus(1, true, 0);
        let k = read(&mut t, 0);
        t.finish(k, site("a.com"), 0);
        t.title_changed(2000);
        assert_eq!(t.poll(2100).0, None);
        for now in (2100..2600).step_by(100) {
            t.title_changed(now);
        }
        assert!(t.poll(2600).0.is_some(), "max wait reached");
    }

    #[test]
    fn a_superseded_answer_is_discarded_and_read_again() {
        let mut t = SiteTracker::default();
        t.focus(1, true, 0);
        let k = read(&mut t, 0);
        t.title_changed(10);
        assert!(!t.finish(k, site("a.com"), 20));
        assert_eq!(t.site(), None);
        let again = read(&mut t, 160);
        assert!(t.finish(again, site("b.com"), 170));
    }

    #[test]
    fn an_unreadable_or_silent_browser_loses_its_site() {
        let mut t = SiteTracker::default();
        t.focus(1, true, 0);
        let k = read(&mut t, 0);
        t.finish(k, site("a.com"), 0);
        let k = read(&mut t, RECHECK_MS);
        assert!(t.finish(k, None, RECHECK_MS + 1));
        assert_eq!(t.site(), None);

        t.observe(1, site("a.com"), 1500);
        let hung = read(&mut t, 1500 + RECHECK_MS);
        let (retry, lost) = t.poll(1500 + RECHECK_MS + TIMEOUT_MS);
        assert!(lost && retry.is_some());
        assert!(!t.finish(hung, site("a.com"), 9000));
    }
}
