//! Platform-neutral pieces of the diagnostic mode: why elements were discarded
//! during a scan, counted so the log can say exactly where a scan lost them.
//!
//! The log never carries element names, window titles, typed keys or search
//! text: only counts, classes, process names, rectangles and timings.

use std::fmt;

/// Why a UI Automation element did not get a label.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Discard {
    Offscreen,
    Disabled,
    NoRectangle,
    EmptyRectangle,
    OutsideBounds,
    NotInteractive,
    ReadError,
    CapReached,
}

impl Discard {
    pub const ALL: [Discard; 8] = [
        Discard::Offscreen,
        Discard::Disabled,
        Discard::NoRectangle,
        Discard::EmptyRectangle,
        Discard::OutsideBounds,
        Discard::NotInteractive,
        Discard::ReadError,
        Discard::CapReached,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Discard::Offscreen => "offscreen",
            Discard::Disabled => "disabled",
            Discard::NoRectangle => "no_rect",
            Discard::EmptyRectangle => "empty_rect",
            Discard::OutsideBounds => "outside_bounds",
            Discard::NotInteractive => "not_interactive",
            Discard::ReadError => "read_error",
            Discard::CapReached => "cap_reached",
        }
    }
}

/// Counts for one pass over one UI Automation root.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ScanStats {
    /// Elements returned by the tree search.
    pub found: usize,
    /// Elements that became labelled candidates.
    pub kept: usize,
    discarded: [usize; 8],
}

impl ScanStats {
    pub fn discard(&mut self, why: Discard) {
        self.discarded[why as usize] += 1;
    }

    pub fn discarded(&self, why: Discard) -> usize {
        self.discarded[why as usize]
    }

    pub fn total_discarded(&self) -> usize {
        self.discarded.iter().sum()
    }

    pub fn add(&mut self, other: &ScanStats) {
        self.found += other.found;
        self.kept += other.kept;
        for (a, b) in self.discarded.iter_mut().zip(other.discarded) {
            *a += b;
        }
    }
}

impl fmt::Display for ScanStats {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "found={} kept={} discarded={}",
            self.found,
            self.kept,
            self.total_discarded()
        )?;
        let reasons: Vec<String> = Discard::ALL
            .iter()
            .filter(|d| self.discarded(**d) > 0)
            .map(|d| format!("{}={}", d.as_str(), self.discarded(*d)))
            .collect();
        if !reasons.is_empty() {
            write!(f, " ({})", reasons.join(", "))?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_each_reason_separately() {
        let mut s = ScanStats {
            found: 10,
            kept: 6,
            ..Default::default()
        };
        s.discard(Discard::Offscreen);
        s.discard(Discard::Offscreen);
        s.discard(Discard::NotInteractive);
        s.discard(Discard::OutsideBounds);
        assert_eq!(s.discarded(Discard::Offscreen), 2);
        assert_eq!(s.total_discarded(), 4);
        assert_eq!(
            s.to_string(),
            "found=10 kept=6 discarded=4 (offscreen=2, outside_bounds=1, not_interactive=1)"
        );
    }

    #[test]
    fn stats_add_up_across_roots() {
        let mut a = ScanStats {
            found: 3,
            kept: 1,
            ..Default::default()
        };
        a.discard(Discard::Disabled);
        let mut b = ScanStats {
            found: 5,
            kept: 4,
            ..Default::default()
        };
        b.discard(Discard::Disabled);
        a.add(&b);
        assert_eq!((a.found, a.kept, a.discarded(Discard::Disabled)), (8, 5, 2));
    }

    #[test]
    fn reason_names_are_unique() {
        let mut names: Vec<_> = Discard::ALL.iter().map(|d| d.as_str()).collect();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), Discard::ALL.len());
    }
}
