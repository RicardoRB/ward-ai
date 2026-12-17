pub fn twice(a: u32, b: u32) {
    for item in [a, b] {
        println!("{item}");
    }
}

pub fn repeated(a: u32) {
    for item in [a; 3] {
        println!("{item}");
    }
}

pub fn ranged() {
    for item in 0..1 {
        println!("{item}");
    }
}

// for item in [name] { go(item); }
pub fn described() -> &'static str {
    "for item in [name] { go(item); }"
}
