fn first(items: &mut std::vec::IntoIter<u32>) {
    for x in items.next() {
        use_it(x);
    }
}

fn from_chars(text: &str) {
    for c in text.chars().next() {
        use_it(c as u32);
    }
}

fn use_it(_x: u32) {}
