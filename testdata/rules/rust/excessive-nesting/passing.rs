fn shallow(a: bool, b: bool, c: bool) {
    if a {
        if b {
            if c {
                step();
            }
        }
    }
}

fn outer(a: bool) {
    inner(|| {
        if a {
            step();
        }
    });
}

fn text() -> &'static str {
    // if a { if b { if c { if d { if e { if f { if g { } } } } } } }
    "if a { if b { if c { if d { if e { if f { if g { } } } } } } }"
}
