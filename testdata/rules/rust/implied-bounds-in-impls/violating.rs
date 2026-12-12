use std::ops::{Deref, DerefMut};
fn guard() -> impl DerefMut<Target = u32> + Deref<Target = u32> {
    Box::new(1u32)
}
fn ordered() -> impl Ord + PartialOrd {
    3u32
}
fn both<'a>(items: &'a [u32]) -> impl Iterator<Item = &'a u32> + DoubleEndedIterator {
    items.iter()
}
