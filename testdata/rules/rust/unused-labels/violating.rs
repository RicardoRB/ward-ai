pub fn run() {
    'outer: loop {
        break;
    }
    'block: {
        let _ = 1;
    }
}
