fn never(a: bool) -> bool {
    a && !a
}

fn always(a: bool) -> bool {
    a || !a
}

fn never_left(a: bool) -> bool {
    !a && a
}

fn field(s: &State) -> bool {
    s.on || !s.on
}

struct State {
    on: bool,
}
