trait Shape {}

struct Config {
    depth: u8,
}

fn build() -> Config {
    Config { depth: 1 }
}

fn dynamic() -> Box<dyn Shape> {
    Box::new(Unit)
}

fn slice() -> Box<[u8]> {
    Box::new([1, 2])
}

fn name() -> Box<str> {
    "n".into()
}

fn generic<T>(value: T) -> Box<T> {
    Box::new(value)
}

pub fn exported() -> Box<Config> {
    Box::new(Config { depth: 1 })
}

impl Config {
    fn same(self) -> Box<Self> {
        Box::new(self)
    }
}

impl Default for Box<Config> {
    fn default() -> Box<Config> {
        Box::new(Config { depth: 0 })
    }
}

fn text() -> &'static str {
    // fn build() -> Box<Config>
    "fn build() -> Box<Config>"
}

struct Page {
    bytes: [u8; 4096],
}

struct Wide {
    first: [u64; 16],
    last: u8,
}

// A field of a type that another file declares leaves the size unknown.
struct Core {
    driver: Driver,
}

struct Holds<T> {
    value: T,
}

fn page() -> Box<Page> {
    make()
}

fn wide() -> Box<Wide> {
    make()
}

fn core() -> Box<Core> {
    make()
}

fn imported() -> Box<Elsewhere> {
    make()
}

fn large_argument() -> Box<Holds<[u8; 512]>> {
    make()
}
