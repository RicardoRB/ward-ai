#[derive(Default)]
struct Config {
    depth: u8,
    name: String,
}

fn build() -> Config {
    let mut config = Config::default();
    config.depth = 3;
    config
}

fn typed() -> Config {
    let mut config: Config = Default::default();
    config.name = String::new();
    config
}
