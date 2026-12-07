use std::borrow::Borrow;

struct Entry;

fn total(items: impl IntoIterator<Item: Borrow<Entry>>) -> usize {
    items.into_iter().count()
}

fn sized<I>(items: I) -> usize
where
    I: IntoIterator<IntoIter: ExactSizeIterator, Item: Borrow<Entry> + Clone>,
{
    items.into_iter().len()
}

fn boxed(source: Box<dyn Iterator<Item: Send + 'static>>) {}

fn nested(values: Vec<Box<dyn Fn() -> Option<impl IntoIterator<Item: Copy>>>>) {}

trait Feed {
    fn pull(&self) -> impl Iterator<Item: Send>;
}

fn mixed<I: Iterator<Item = u8, Item: Copy>>(source: I) {}
