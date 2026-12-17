struct Config {
    retries: u32,
    verbose: bool,
}

impl Default for Config {
    fn default() -> Self {
        Config { retries: 3, verbose: false }
    }
}

struct Mixed {
    retries: u32,
    name: String,
}

impl Default for Mixed {
    fn default() -> Self {
        Self { retries: 0, name: String::from("x") }
    }
}

// impl Default for Config { fn default() -> Self { Config { retries: 0 } } } in a comment
const NOTE: &str = "impl Default for Config { fn default() -> Self { Config { retries: 0 } } }";
