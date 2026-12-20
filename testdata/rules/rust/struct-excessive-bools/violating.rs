struct Flags {
    a: bool,
    b: bool,
    pub c: bool,
    d: bool,
}

pub struct Settings<T> {
    name: String,
    verbose: bool,
    quiet: bool,
    value: T,
    force: bool,
    dry_run: bool,
}

mod inner {
    #[derive(Debug, Clone)]
    pub(crate) struct Nested {
        pub a: bool,
        pub b: bool,
        pub c: bool,
        pub d: bool,
        pub e: bool,
    }
}

fn local() {
    struct InFunction {
        a: bool,
        b: bool,
        c: bool,
        d: bool,
    }
}
