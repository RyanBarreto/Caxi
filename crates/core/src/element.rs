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
}

/// Coarse, platform-neutral classification of a UI element.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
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
}
