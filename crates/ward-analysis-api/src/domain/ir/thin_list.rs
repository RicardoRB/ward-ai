//! A list of one pointer for a part of a flow graph that is empty almost everywhere.

use std::fmt;
use std::hash::{Hash, Hasher};
use std::ops::{Deref, DerefMut};

/// A list that holds nothing but one pointer while it is empty, as the annotations of nine sites of
/// ten are (#1395). It reads, compares, hashes and prints as a slice.
#[derive(Clone)]
pub struct ThinList<T>(Option<Box<Vec<T>>>);

impl<T> ThinList<T> {
    /// Adds `item` after the others.
    pub fn push(&mut self, item: T) {
        self.0.get_or_insert_default().push(item);
    }

    /// Keeps the items that `keep` holds to, in order.
    pub fn retain(&mut self, keep: impl FnMut(&T) -> bool) {
        if let Some(items) = self.0.as_mut() {
            items.retain(keep);
            if items.is_empty() {
                self.0 = None;
            }
        }
    }
}

impl<T> Extend<T> for ThinList<T> {
    fn extend<I: IntoIterator<Item = T>>(&mut self, items: I) {
        items.into_iter().for_each(|item| self.push(item));
    }
}

impl<T> Default for ThinList<T> {
    fn default() -> Self {
        Self(None)
    }
}

impl<T> Deref for ThinList<T> {
    type Target = [T];

    fn deref(&self) -> &[T] {
        self.0.as_deref().map_or(&[], Vec::as_slice)
    }
}

impl<T> DerefMut for ThinList<T> {
    fn deref_mut(&mut self) -> &mut [T] {
        self.0.as_deref_mut().map_or(&mut [], Vec::as_mut_slice)
    }
}

impl<T: fmt::Debug> fmt::Debug for ThinList<T> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&**self, formatter)
    }
}

impl<T: PartialEq> PartialEq for ThinList<T> {
    fn eq(&self, other: &Self) -> bool {
        **self == **other
    }
}

impl<T: Eq> Eq for ThinList<T> {}

impl<T: Hash> Hash for ThinList<T> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        (**self).hash(state);
    }
}

impl<T> From<Vec<T>> for ThinList<T> {
    fn from(mut items: Vec<T>) -> Self {
        items.shrink_to_fit();
        Self((!items.is_empty()).then(|| Box::new(items)))
    }
}

impl<T> FromIterator<T> for ThinList<T> {
    fn from_iter<I: IntoIterator<Item = T>>(items: I) -> Self {
        items.into_iter().collect::<Vec<_>>().into()
    }
}

impl<'a, T> IntoIterator for &'a ThinList<T> {
    type Item = &'a T;
    type IntoIter = std::slice::Iter<'a, T>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_empty_list_holds_no_allocation_and_a_full_one_reads_like_a_vec() {
        let empty: ThinList<u32> = Vec::new().into();
        assert!(empty.0.is_none() && empty.is_empty() && empty == ThinList::default());
        let mut list = empty.clone();
        list.push(2);
        list.push(3);
        assert_eq!((&*list, format!("{list:?}")), (&[2, 3][..], format!("{:?}", vec![2, 3])));
        list.retain(|item| *item > 2);
        assert_eq!(&*list, [3]);
        list.retain(|_| false);
        assert!(list.0.is_none(), "an emptied list lets its allocation go");
        list.extend([1]);
        assert_eq!(&*list, [1]);
        assert_eq!(std::mem::size_of::<ThinList<String>>(), 8);
    }
}
