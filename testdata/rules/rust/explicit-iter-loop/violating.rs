fn sum(values: &Vec<u32>, other: &mut Vec<u32>) -> u32 {
    let mut total = 0;
    for value in values.iter() {
        total += value;
    }
    for value in other.iter_mut() {
        *value += 1;
    }
    total
}

struct Bag(Vec<u32>);

impl<'a> IntoIterator for &'a Bag {
    type Item = &'a u32;
    type IntoIter = std::slice::Iter<'a, u32>;
    fn into_iter(self) -> Self::IntoIter {
        self.0.iter()
    }
}

struct Store {
    buckets: Box<[u32]>,
}

fn all(bag: &Bag, store: &Store, events: &Events) {
    for x in bag.iter() {
        record(x);
    }
    for bucket in store.buckets.iter() {
        record(bucket);
    }
    let pending = select(events);
    for event in pending.iter() {
        record(event);
    }
}

struct Shadow {
    globs: Override,
}

// The type of `low` is declared in another file, so the field of this file says nothing about `low.globs`.
fn elsewhere(low: &LowArgs) {
    for glob in low.globs.iter() {
        add(glob);
    }
}

type Items = Vec<u8>;

fn aliased(items: &Items, rx: &std::sync::mpsc::Receiver<u8>) {
    for item in items.iter() {
        see(item);
    }
    for message in rx.iter() {
        see(message);
    }
}
