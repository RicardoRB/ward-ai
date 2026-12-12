fn grade(score: u32) -> u32 {
    if score > 90 {
        1
    } else if score > 50 {
        2
    } else {
        3
    }
}

fn plain(flag: bool) {
    if flag {
        run();
    }
}

fn two(flag: bool) {
    if flag {
        run();
    } else {
        run();
    }
}

fn run() {}

fn text() -> &'static str {
    "if a {} else if b {}"
}
// if a {} else if b {}
