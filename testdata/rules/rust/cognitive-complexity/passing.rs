fn flat(a: bool, b: bool, c: bool) {
    if a {
        step();
    } else if b {
        step();
    } else if c {
        step();
    } else {
        step();
    }
    for item in 0..3 {
        if item > 1 {
            step();
        }
    }
    match a {
        true => step(),
        false => step(),
    }
}

fn text() -> &'static str {
    // if a { if b { if c { if d { if e { if f { if g { } } } } } } }
    "if a { if b { if c { if d { if e { if f { if g { } } } } } } }"
}
