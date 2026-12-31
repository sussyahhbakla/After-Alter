//! In which order the Project panel lists the items of a folder, as After Effects 26.2.1 does
//! (docs/reference/ae/interaction/project-panel-order.md): by one column, and what is the same
//! there by its kind, then by its name.

use std::cmp::Ordering;
use std::collections::BTreeSet;

use bae_motion::name_order::by_name;

/// The column the list is sorted by, and which way each is.
#[derive(Clone, Debug, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
pub(crate) struct Order {
    /// Its English title.
    pub by: String,
    /// The columns that go downwards: each keeps its way while it is another's turn.
    down: BTreeSet<String>,
}

impl Default for Order {
    fn default() -> Self {
        Self {
            by: "Name".to_owned(),
            down: BTreeSet::new(),
        }
    }
}

impl Order {
    /// A click on the title of `column`: it is its turn, and the other way round when it was
    /// already.
    pub fn click(&mut self, column: &str) {
        if self.by != column {
            self.by = column.to_owned();
        } else if !self.down.remove(column) {
            self.down.insert(column.to_owned());
        }
    }

    pub fn is_descending(&self) -> bool {
        self.down.contains(&self.by)
    }

    /// Puts `items` in this order, which they are in as they were made. The other way round
    /// everything is, also what is the same.
    pub fn sort<T>(&self, items: &mut [T], key: impl FnMut(&T) -> Key) {
        items.sort_by_cached_key(key);
        if self.is_descending() {
            items.reverse();
        }
    }
}

/// What an item is sorted by. Without a number it has 0, without a text none.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Key {
    /// Of the column: a number or two (width and height), or a text.
    pub numbers: [f64; 2],
    pub text: String,
    /// Folders, comps, files, then what is none; and which of these.
    pub kind: (u8, String),
    pub name: String,
}

impl Eq for Key {}

impl PartialOrd for Key {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Key {
    fn cmp(&self, other: &Self) -> Ordering {
        let [a, b] = self.numbers;
        let [c, d] = other.numbers;
        (a.total_cmp(&c))
            .then(b.total_cmp(&d))
            .then_with(|| by_name(&self.text, &other.text))
            .then(self.kind.0.cmp(&other.kind.0))
            .then_with(|| by_name(&self.kind.1, &other.kind.1))
            .then_with(|| by_name(&self.name, &other.name))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_click_turns_it_round_and_each_column_keeps_its_way() {
        let mut order = Order::default();
        assert!(!order.is_descending());
        let down = ["Name", "Name", "Type", "Type", "Size", "Type", "Type"].map(|column| {
            order.click(column);
            assert_eq!(order.by, column);
            order.is_descending()
        });
        assert_eq!(down, [true, false, false, true, false, true, false]);
    }
}
