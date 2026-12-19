/// A rectangle in screen coordinates (physical pixels).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Rect {
    pub fn new(left: i32, top: i32, right: i32, bottom: i32) -> Self {
        Self {
            left,
            top,
            right,
            bottom,
        }
    }
    pub fn width(&self) -> i32 {
        self.right - self.left
    }
    pub fn height(&self) -> i32 {
        self.bottom - self.top
    }
    pub fn is_empty(&self) -> bool {
        self.width() <= 0 || self.height() <= 0
    }
    pub fn center(&self) -> (i32, i32) {
        ((self.left + self.right) / 2, (self.top + self.bottom) / 2)
    }
    pub fn area(&self) -> i64 {
        if self.is_empty() {
            0
        } else {
            i64::from(self.width()) * i64::from(self.height())
        }
    }
    /// The part shared with `other`, if any.
    pub fn intersect(&self, other: &Rect) -> Option<Rect> {
        let r = Rect::new(
            self.left.max(other.left),
            self.top.max(other.top),
            self.right.min(other.right),
            self.bottom.min(other.bottom),
        );
        (!r.is_empty()).then_some(r)
    }
}

/// Coarse, platform-neutral classification of a UI element.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Role {
    Button,
    Link,
    MenuItem,
    Tab,
    CheckBox,
    RadioButton,
    ComboBox,
    TextInput,
    ListItem,
    TreeItem,
    Other,
}

/// An interactive element found through the accessibility API.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Element {
    pub rect: Rect,
    pub name: String,
    pub role: Role,
}

/// Overlap (intersection over union) from which two rectangles count as the
/// same spot even though they are not identical.
const NEAR_DUPLICATE_IOU: f64 = 0.85;

fn iou(a: &Rect, b: &Rect) -> f64 {
    let Some(i) = a.intersect(b) else { return 0.0 };
    let inter = i.area() as f64;
    inter / (a.area() as f64 + b.area() as f64 - inter)
}

/// Like [`dedupe_by_rect`], but also drops elements that almost coincide with
/// one already kept (e.g. a Start-menu tile and the button inside it, whose
/// bounds differ by a few pixels). Distinct neighbours and elements that
/// merely sit inside a larger one are kept. Returns the indices kept, in order.
pub fn dedupe_near(elements: &[Element]) -> Vec<usize> {
    let mut kept: Vec<usize> = Vec::new();
    for (i, e) in elements.iter().enumerate() {
        if e.rect.is_empty() {
            continue;
        }
        if kept.iter().any(|&k| {
            elements[k].rect == e.rect || iou(&elements[k].rect, &e.rect) >= NEAR_DUPLICATE_IOU
        }) {
            continue;
        }
        kept.push(i);
    }
    kept
}

/// Order-independent fingerprint of what a scan found (position, name, role).
/// Equal fingerprints mean the labels on screen are still correct.
pub fn fingerprint(elements: &[Element]) -> u64 {
    use std::hash::{Hash, Hasher};
    elements
        .iter()
        .map(|e| {
            let mut h = std::collections::hash_map::DefaultHasher::new();
            (e.rect, &e.name, e.role).hash(&mut h);
            h.finish()
        })
        .fold(elements.len() as u64, |acc, h| acc.wrapping_add(h))
}

/// Whether two [`fingerprint`] values describe the same content.
pub fn fingerprint_eq(a: u64, b: u64) -> bool {
    a == b
}

/// Keeps only the first element for each distinct rectangle.
///
/// Accessibility trees often expose a wrapper and its child with identical
/// bounds, which would otherwise produce two hints on the same spot.
/// Returns the indices (into the input) of the elements that were kept.
pub fn dedupe_by_rect(elements: &[Element]) -> Vec<usize> {
    let mut seen = std::collections::HashSet::new();
    elements
        .iter()
        .enumerate()
        .filter(|(_, e)| !e.rect.is_empty() && seen.insert(e.rect))
        .map(|(i, _)| i)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn el(l: i32, t: i32, r: i32, b: i32) -> Element {
        Element {
            rect: Rect::new(l, t, r, b),
            name: String::new(),
            role: Role::Button,
        }
    }

    #[test]
    fn dedupe_removes_same_rect_and_empty() {
        let v = vec![
            el(0, 0, 10, 10),
            el(0, 0, 10, 10),
            el(5, 5, 5, 20),
            el(1, 1, 9, 9),
        ];
        assert_eq!(dedupe_by_rect(&v), vec![0, 3]);
    }

    #[test]
    fn center_is_midpoint() {
        assert_eq!(Rect::new(0, 0, 10, 20).center(), (5, 10));
    }

    fn el_named(l: i32, t: i32, r: i32, b: i32, name: &str) -> Element {
        Element {
            rect: Rect::new(l, t, r, b),
            name: name.into(),
            role: Role::ListItem,
        }
    }

    #[test]
    fn intersect_and_area() {
        let a = Rect::new(0, 0, 100, 100);
        assert_eq!(a.area(), 10_000);
        assert_eq!(
            a.intersect(&Rect::new(50, 50, 150, 150)),
            Some(Rect::new(50, 50, 100, 100))
        );
        assert_eq!(
            a.intersect(&Rect::new(100, 0, 200, 100)),
            None,
            "touching only"
        );
        assert_eq!(Rect::new(5, 5, 5, 9).area(), 0);
    }

    #[test]
    fn near_duplicates_are_dropped_but_neighbours_and_children_stay() {
        let v = vec![
            el_named(0, 0, 100, 100, "tile"),
            el_named(2, 2, 99, 98, "button inside the tile"), // a few px smaller: same spot
            el_named(104, 0, 204, 100, "next tile"),          // neighbour
            el_named(10, 10, 40, 40, "small child"),          // much smaller: a real control
        ];
        assert_eq!(dedupe_near(&v), vec![0, 2, 3]);
    }

    #[test]
    fn dedupe_near_keeps_everything_dedupe_by_rect_keeps_when_distinct() {
        let v = vec![
            el_named(0, 0, 10, 10, "a"),
            el_named(0, 10, 10, 20, "b"),
            el_named(0, 0, 10, 10, "dup"),
        ];
        assert_eq!(dedupe_by_rect(&v), vec![0, 1]);
        assert_eq!(dedupe_near(&v), vec![0, 1]);
        assert!(dedupe_near(&[el_named(5, 5, 5, 5, "empty")]).is_empty());
    }

    #[test]
    fn fingerprint_ignores_order_but_notices_changes() {
        let a = el_named(0, 0, 10, 10, "A");
        let b = el_named(0, 20, 10, 30, "B");
        let f = fingerprint(&[a.clone(), b.clone()]);
        assert_eq!(f, fingerprint(&[b.clone(), a.clone()]));
        assert_ne!(
            f,
            fingerprint(std::slice::from_ref(&a)),
            "one element fewer"
        );
        assert_ne!(
            f,
            fingerprint(&[a.clone(), el_named(0, 20, 10, 31, "B")]),
            "moved"
        );
        assert_ne!(
            f,
            fingerprint(&[a, el_named(0, 20, 10, 30, "C")]),
            "renamed"
        );
        assert_eq!(fingerprint(&[]), fingerprint(&[]));
    }
}
