pub fn show(items: Vec<u32>) {
    let mut iter = items.into_iter();
    while let Some(item) = iter.next() {
        println!("{item}");
    }
}

fn drained(items: Vec<u32>, more: Vec<u32>) {
    let mut rest = items.into_iter();
    while let Some(item) = rest.next() {
        record(item);
    }
    let other = more.into_iter();
    record(other);
}
