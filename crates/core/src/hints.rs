use std::collections::VecDeque;
use std::fmt;

/// Smallest alphabet accepted by [`validate_alphabet`]. With fewer letters,
/// labels become impractically long on busy windows.
pub const MIN_ALPHABET_LEN: usize = 4;
/// Largest alphabet accepted (all ASCII letters and digits).
pub const MAX_ALPHABET_LEN: usize = 36;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AlphabetError {
    Empty,
    TooShort {
        min: usize,
    },
    TooLong {
        max: usize,
    },
    /// Only ASCII letters and digits are accepted: they map to the same
    /// physical keys on every keyboard layout.
    InvalidChar(char),
    Duplicate(char),
}

impl fmt::Display for AlphabetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AlphabetError::Empty => f.write_str("alphabet is empty"),
            AlphabetError::TooShort { min } => {
                write!(f, "alphabet needs at least {min} characters")
            }
            AlphabetError::TooLong { max } => write!(f, "alphabet has more than {max} characters"),
            AlphabetError::InvalidChar(c) => write!(f, "invalid character '{c}'"),
            AlphabetError::Duplicate(c) => write!(f, "duplicate character '{c}'"),
        }
    }
}

impl std::error::Error for AlphabetError {}

impl AlphabetError {
    /// The explanation shown to the user.
    pub fn message(&self) -> crate::Message {
        use crate::Message;
        match self {
            AlphabetError::Empty => Message::new("alphabet.empty"),
            AlphabetError::TooShort { min } => Message::new("alphabet.too_short").arg("min", min),
            AlphabetError::TooLong { max } => Message::new("alphabet.too_long").arg("max", max),
            AlphabetError::InvalidChar(c) => Message::new("alphabet.invalid_char").arg("char", c),
            AlphabetError::Duplicate(c) => Message::new("alphabet.duplicate").arg("char", c),
        }
    }
}

/// Validates a user-supplied alphabet and returns it normalised (lowercase,
/// surrounding whitespace removed).
pub fn validate_alphabet(input: &str) -> Result<String, AlphabetError> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err(AlphabetError::Empty);
    }
    let mut out = String::new();
    for c in trimmed.chars() {
        if !c.is_ascii_alphanumeric() {
            return Err(AlphabetError::InvalidChar(c));
        }
        let lower = c.to_ascii_lowercase();
        if out.contains(lower) {
            return Err(AlphabetError::Duplicate(lower));
        }
        out.push(lower);
    }
    if out.len() < MIN_ALPHABET_LEN {
        return Err(AlphabetError::TooShort {
            min: MIN_ALPHABET_LEN,
        });
    }
    if out.len() > MAX_ALPHABET_LEN {
        return Err(AlphabetError::TooLong {
            max: MAX_ALPHABET_LEN,
        });
    }
    Ok(out)
}

/// Generates `count` prefix-free labels from `alphabet`.
///
/// Prefix-free means no label is the beginning of another, so typing a label
/// completely is never ambiguous. Shorter labels come first.
/// Returns an empty list if `count == 0` or the alphabet has fewer than 2
/// distinct characters.
pub fn generate_labels(alphabet: &str, count: usize) -> Vec<String> {
    let mut chars: Vec<char> = Vec::new();
    for c in alphabet.chars() {
        let c = c.to_ascii_lowercase();
        if !chars.contains(&c) {
            chars.push(c);
        }
    }
    if count == 0 || chars.len() < 2 {
        return Vec::new();
    }

    // The queue always holds the current leaves of the label tree.
    let mut queue: VecDeque<String> = VecDeque::from([String::new()]);
    while queue.len() < count || queue.front().is_some_and(|s| s.is_empty()) {
        let prefix = queue.pop_front().expect("queue is never empty");
        for &c in &chars {
            let mut s = prefix.clone();
            s.push(c);
            queue.push_back(s);
        }
    }
    queue.into_iter().take(count).collect()
}

/// Result of comparing typed keys against the hint labels.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MatchState {
    /// Nothing starts with what was typed.
    NoMatch,
    /// Several (or one, still incomplete) labels start with what was typed.
    Partial(Vec<usize>),
    /// The typed text is exactly one label; carries the element index.
    Exact(usize),
}

/// The labels assigned to one batch of elements.
#[derive(Debug, Clone)]
pub struct HintSet {
    labels: Vec<String>,
}

impl HintSet {
    pub fn new(alphabet: &str, count: usize) -> Self {
        Self {
            labels: generate_labels(alphabet, count),
        }
    }

    pub fn len(&self) -> usize {
        self.labels.len()
    }

    pub fn is_empty(&self) -> bool {
        self.labels.is_empty()
    }

    pub fn label(&self, index: usize) -> &str {
        &self.labels[index]
    }

    pub fn matching(&self, typed: &str) -> MatchState {
        let typed = typed.to_ascii_lowercase();
        let hits: Vec<usize> = self
            .labels
            .iter()
            .enumerate()
            .filter(|(_, l)| l.starts_with(&typed))
            .map(|(i, _)| i)
            .collect();
        match hits.as_slice() {
            [] => MatchState::NoMatch,
            [i] if self.labels[*i] == typed => MatchState::Exact(*i),
            _ => MatchState::Partial(hits),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn produces_requested_count_of_unique_labels() {
        for n in [1, 2, 9, 10, 50, 500] {
            let labels = generate_labels("asdfghjkl", n);
            assert_eq!(labels.len(), n);
            let mut sorted = labels.clone();
            sorted.sort();
            sorted.dedup();
            assert_eq!(sorted.len(), n, "labels must be unique for n={n}");
        }
    }

    #[test]
    fn labels_are_prefix_free() {
        let labels = generate_labels("asdf", 40);
        for (i, a) in labels.iter().enumerate() {
            for (j, b) in labels.iter().enumerate() {
                if i != j {
                    assert!(!b.starts_with(a.as_str()), "{a} is a prefix of {b}");
                }
            }
        }
    }

    #[test]
    fn degenerate_inputs_return_empty() {
        assert!(generate_labels("a", 5).is_empty());
        assert!(generate_labels("aaaa", 5).is_empty());
        assert!(generate_labels("asdf", 0).is_empty());
    }

    #[test]
    fn matching_states() {
        let set = HintSet::new("ab", 4); // aa ab ba bb
        assert_eq!(set.matching(""), MatchState::Partial(vec![0, 1, 2, 3]));
        assert_eq!(set.matching("a"), MatchState::Partial(vec![0, 1]));
        assert_eq!(set.matching("ba"), MatchState::Exact(2));
        assert_eq!(set.matching("BB"), MatchState::Exact(3));
        assert_eq!(set.matching("c"), MatchState::NoMatch);
    }

    #[test]
    fn alphabet_validation() {
        assert_eq!(
            validate_alphabet(" ASDFghjkl "),
            Ok("asdfghjkl".to_string())
        );
        assert_eq!(validate_alphabet(""), Err(AlphabetError::Empty));
        assert_eq!(validate_alphabet("   "), Err(AlphabetError::Empty));
        assert_eq!(
            validate_alphabet("asd"),
            Err(AlphabetError::TooShort { min: 4 })
        );
        assert_eq!(
            validate_alphabet("asdfa"),
            Err(AlphabetError::Duplicate('a'))
        );
        assert_eq!(
            validate_alphabet("asdF f"),
            Err(AlphabetError::InvalidChar(' '))
        );
        assert_eq!(
            validate_alphabet("asdf\u{e7}"),
            Err(AlphabetError::InvalidChar('\u{e7}'))
        );
        assert_eq!(
            validate_alphabet("asdfA"),
            Err(AlphabetError::Duplicate('a'))
        );
    }

    #[test]
    fn validated_alphabets_always_produce_working_labels() {
        for a in ["asdf", "asdfghjkl", "abcdefghijklmnopqrstuvwxyz0123456789"] {
            let a = validate_alphabet(a).unwrap();
            let labels = generate_labels(&a, 300);
            assert_eq!(labels.len(), 300);
            let set = HintSet::new(&a, 300);
            for i in 0..300 {
                assert_eq!(set.matching(set.label(i)), MatchState::Exact(i));
            }
        }
    }
}
