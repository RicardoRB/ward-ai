pub fn first(mut it: std::vec::IntoIter<i32>) {
    loop {
        let x = match it.next() {
            Some(x) => x,
            None => break,
        };
        drop(x);
    }
}
