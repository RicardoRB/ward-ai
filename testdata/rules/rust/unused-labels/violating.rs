pub fn run() {
    'outer: loop {
        break;
    }
    'block: {
        let _ = 1;
    }
}

pub fn underscore_inside() {
    'search_: for _ in 0..3 {}
}
