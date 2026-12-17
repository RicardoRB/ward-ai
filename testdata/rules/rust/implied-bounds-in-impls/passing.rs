use std::ops::{Deref, DerefMut};
fn guard() -> impl DerefMut<Target = u32> {
    Box::new(1u32)
}
fn ordered() -> impl Ord + Clone {
    3u32
}
fn both<'a>(items: &'a [u32]) -> impl DoubleEndedIterator<Item = &'a u32> {
    let note = "impl Ord + PartialOrd";
    // fn ordered() -> impl Ord + PartialOrd
    let _ = note;
    items.iter()
}
