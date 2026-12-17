struct Config {
    retries: u32,
    verbose: bool,
    name: String,
}

impl Default for Config {
    fn default() -> Self {
        Config { retries: 0, verbose: false, name: String::new() }
    }
}

struct Empty {
    items: Vec<u8>,
}

impl Default for Empty {
    fn default() -> Self {
        Self { items: Vec::new() }
    }
}
