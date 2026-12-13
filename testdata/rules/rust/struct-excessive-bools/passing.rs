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
