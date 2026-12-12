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
