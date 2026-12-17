fn different(a: bool, b: bool) -> bool {
    a && !b
}

fn plain(a: bool) -> bool {
    a || a
}

fn field(s: &State, t: &State) -> bool {
    s.on || !t.on
}

struct State {
    on: bool,
}

fn text() -> &'static str {
    "a && !a"
}
// a && !a
