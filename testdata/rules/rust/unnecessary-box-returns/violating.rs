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

fn sixteen() -> Box<Sixteen> {
    make()
}

mod small {
    pub struct Big(u8);
}

struct Holder;

mod wide {
    pub struct Holder {
        bytes: [u8; 512],
    }
}

fn boxed() -> Box<Holder> {
    Box::new(Holder)
}

enum Shape {
    Point,
    Line(u32, u32),
    Named { name: String, at: Option<(u8, &'static str)> },
}

fn shape() -> Box<Shape> {
    make()
}

struct Token(u8);

mod from_below {
    use super::Token;

    fn imported() -> Box<Token> {
        Box::new(Token(1))
    }
}
