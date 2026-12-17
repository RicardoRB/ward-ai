fn set(c: bool) -> bool {
    let mut done = false;
    if c {
        done = true;
    } else {
        done = true;
    }
    done
}

fn other_targets(c: bool, a: &mut bool, b: &mut bool) {
    if c {
        *a = true;
    } else {
        *b = false;
    }
}

fn more_work(c: bool, a: &mut bool) {
    if c {
        *a = true;
        log();
    } else {
        *a = false;
    }
}

fn log() {}

fn text() -> &'static str {
    "if c { x = true } else { x = false }"
}
// if c { x = true } else { x = false }
