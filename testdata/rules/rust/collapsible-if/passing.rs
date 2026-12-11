pub fn both(a: bool, b: bool) {
    if a && b {
        println!("both");
    }
}

pub fn with_else(a: bool, b: bool) {
    if a {
        if b {
            println!("both");
        }
    } else {
        println!("not a");
    }
}

pub fn inner_else(a: bool, b: bool) {
    if a {
        if b {
            println!("both");
        } else {
            println!("only a");
        }
    }
}

pub fn more_work(a: bool, b: bool) {
    if a {
        println!("a");
        if b {
            println!("both");
        }
    }
}

pub fn pattern(a: Option<u8>, b: bool) {
    if let Some(x) = a {
        if b {
            println!("{x}");
        }
    }
}

// if a { if b { go(); } }
pub fn described() -> &'static str {
    "if a { if b { go(); } }"
}
