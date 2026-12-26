//! The parts of a text that change, and all of them that can change at a time.

use std::ops::Range;

/// A part of the text and what takes its place.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Change {
    /// Nothing takes the place of this part.
    Cut(Range<usize>),
    /// This text does.
    Put(Range<usize>, String),
    /// Items go where nothing was.
    Insert(Insertion),
}

/// Items that go in one place, one after another.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Insertion {
    /// Where.
    pub at: usize,
    /// What goes before the first one. Items with another one never go together: they are of another table.
    pub lead: String,
    /// The items.
    pub items: Vec<String>,
    /// What goes between two of them.
    pub separator: &'static str,
    /// What goes after the last one.
    pub trail: &'static str,
}

/// Changes that were found over one reading of the text, at most so many.
#[derive(Debug)]
pub(super) struct Changes {
    found: Vec<Change>,
    most: usize,
    /// Whether one of them has no place in the text, which happens with a form that no file has.
    is_impossible: bool,
}

impl Changes {
    /// None yet, of at most `most`.
    pub const fn new(most: usize) -> Self {
        Self {
            found: Vec::new(),
            most,
            is_impossible: false,
        }
    }

    /// Whether no other one is taken: the next reading finds it.
    pub fn is_full(&self) -> bool {
        self.found.len() >= self.most
    }

    /// Take the change that `make` finds, unless there are enough: then it does not even look.
    pub fn add(&mut self, make: impl FnOnce() -> Option<Change>) {
        if !self.is_full() {
            let made = make();
            self.is_impossible |= made.is_none();
            self.found.extend(made);
        }
    }

    pub const fn is_empty(&self) -> bool {
        self.found.is_empty() && !self.is_impossible
    }

    /// `text` with those that do not touch each other, and how many they are: at least one, and the next reading finds the
    /// others. `None` when one has no place in the text.
    pub fn applied(self, text: &str) -> Option<(String, usize)> {
        if self.is_impossible {
            return None;
        }
        let (mut parts, mut insertions) = (Vec::new(), Vec::new());
        for change in self.found {
            match change {
                Change::Cut(range) => parts.push((range, String::new())),
                Change::Put(range, new) => parts.push((range, new)),
                Change::Insert(insertion) => insertions.push(insertion),
            }
        }
        parts.sort_by_key(|(range, _)| (range.start, range.end));
        let mut end = 0;
        parts.retain(|(range, _)| {
            let is_free = range.start >= end;
            end = if is_free { range.end } else { end };
            is_free
        });
        let insertions = together(insertions, &parts);
        let count = parts.len() + insertions.iter().map(|insertion| insertion.items.len()).sum::<usize>();
        parts.extend(insertions.into_iter().map(|insertion| {
            let items = insertion.items.join(insertion.separator);
            let new = format!("{}{items}{}", insertion.lead, insertion.trail);
            (insertion.at..insertion.at, new)
        }));
        parts.sort_by_key(|(range, _)| range.start);
        let (mut changed, mut end) = (String::with_capacity(text.len()), 0);
        for (range, new) in parts {
            changed.push_str(text.get(end..range.start)?);
            changed.push_str(&new);
            // A part outside the text is no part of it.
            text.get(range.clone())?;
            end = range.end;
        }
        changed.push_str(text.get(end..)?);
        Some((changed, count))
    }
}

/// `insertions` without those that touch one of `parts`, whose comma or whose line may go, and with those of one table in
/// one place put together.
fn together(insertions: Vec<Insertion>, parts: &[(Range<usize>, String)]) -> Vec<Insertion> {
    let mut kept: Vec<Insertion> = Vec::new();
    for insertion in insertions {
        if parts
            .iter()
            .any(|(range, _)| (range.start..=range.end).contains(&insertion.at))
        {
            continue;
        }
        match kept.iter_mut().find(|other| other.at == insertion.at) {
            Some(other) if other.lead == insertion.lead => other.items.extend(insertion.items),
            Some(_) => {}
            None => kept.push(insertion),
        }
    }
    kept
}
