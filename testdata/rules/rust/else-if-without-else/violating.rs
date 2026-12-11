fn grade(score: u32) -> u32 {
    let mut out = 0;
    if score > 90 {
        out = 1;
    } else if score > 50 {
        out = 2;
    }
    out
}

fn chain(a: bool, b: bool, c: bool) {
    if a {
        run();
    } else if b {
        run();
    } else if c {
        run();
    }
}

fn run() {}
