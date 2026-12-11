pub fn show(items: Vec<u32>) {
    let mut iter = items.into_iter();
    while let Some(item) = iter.next() {
        println!("{item}");
    }
}
