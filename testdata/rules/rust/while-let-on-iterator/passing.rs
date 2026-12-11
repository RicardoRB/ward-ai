pub fn show(items: Vec<u32>) {
    for item in items {
        println!("{item}");
    }
}

pub fn paired(items: Vec<u32>) {
    let mut iter = items.into_iter();
    while let Some(first) = iter.next() {
        let second = iter.next();
        println!("{first} {second:?}");
    }
}
