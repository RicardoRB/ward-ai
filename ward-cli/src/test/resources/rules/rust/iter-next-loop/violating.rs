pub fn over_next_of_iter(v: &[i32]) {
    for x in v.iter().next() {
        println!("{x}");
    }
}

pub fn over_next_of_chars(s: &str) {
    let mut chars = s.chars();
    for c in chars.next() {
        println!("{c}");
    }
}

pub fn over_next_of_lines(text: &str) {
    let mut lines = text.lines();
    for line in lines.next() {
        println!("{line}");
    }
}
