pub fn both(a: bool, b: bool) {
    if a {
        if b {
            println!("both");
        }
    }
}

pub fn compared(x: u32) {
    if x > 3 {
        if x < 9 {
            println!("{x}");
            println!("inside");
        }
    }
}
