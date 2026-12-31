struct Config {
    depth: u8,
}

fn build() -> Box<Config> {
    Box::new(Config { depth: 1 })
}

struct Wrapper<T>(T);

fn wrap() -> Box<Wrapper<u8>> {
    Box::new(Wrapper(1))
}

impl Config {
    fn fresh() -> Box<Config> {
        Box::new(Config { depth: 0 })
    }
}

struct Sixteen {
    words: [u64; 16],
}

enum Shape {
    Point,
    Line(u32, u32),
    Named { name: String, at: Option<(u8, &'static str)> },
}

fn sixteen() -> Box<Sixteen> {
    make()
}

fn shape() -> Box<Shape> {
    make()
}
