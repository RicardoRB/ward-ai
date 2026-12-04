pub fn over_the_iterator(v: &[i32]) {
    for x in v.iter() {
        println!("{x}");
    }
}

pub fn first_if_any(s: &str) {
    let mut chars = s.chars();
    if let Some(c) = chars.next() {
        println!("{c}");
    }
}

pub fn over_an_option(o: Option<i32>) {
    for x in o {
        println!("{x}");
    }
}

pub fn over_by_ref(s: &str) {
    let mut chars = s.chars();
    for c in chars.by_ref() {
        println!("{c}");
    }
}

pub struct Source {
    pending: Vec<u8>,
}

impl Source {
    pub fn next(&mut self) -> Vec<u8> {
        std::mem::take(&mut self.pending)
    }

    pub fn drain(&mut self) {
        for byte in self.next() {
            println!("{byte}");
        }
    }
}
