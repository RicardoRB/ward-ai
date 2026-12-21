struct Flags {
    a: bool,
    b: bool,
    c: bool,
    name: String,
}

// struct Flags { a: bool, b: bool, c: bool, d: bool }
const TEXT: &str = "struct Flags { a: bool, b: bool, c: bool, d: bool }";

#[derive(Debug, Parser)]
struct Opts {
    all: bool,
    long: bool,
    quiet: bool,
    hidden: bool,
}

enum Event {
    Changed { a: bool, b: bool, c: bool },
}

struct Split {
    a: bool,
    b: bool,
    c: bool,
    name: String,
    inner: Inner,
}

struct Inner {
    d: bool,
}

struct Tuple(bool, bool, bool, bool);
