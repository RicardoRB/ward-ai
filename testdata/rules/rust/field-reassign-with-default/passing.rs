#[derive(Default)]
struct Config {
    depth: u8,
    name: String,
}

fn build() -> Config {
    Config { depth: 3, ..Default::default() }
}

fn later() -> Config {
    let mut config = Config::default();
    println!("start");
    config.depth = 3;
    config
}

fn text() -> &'static str {
    // let mut c = Config::default(); c.depth = 3;
    "let mut c = Config::default(); c.depth = 3;"
}
