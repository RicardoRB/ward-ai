fn drain(items: &mut std::vec::IntoIter<u32>) {
    while let Some(x) = items.next() {
        use_it(x);
    }
}

fn plain(items: Vec<u32>) {
    for x in items.iter() {
        use_it(*x);
    }
}

fn use_it(_x: u32) {}

fn text() -> &'static str {
    "for x in it.next() {}"
}
// for x in it.next() {}
