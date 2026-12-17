pub fn make() -> String {
    let text: String = Default::default();
    text
}

pub struct Config {
    pub depth: u32,
}

pub fn config() -> Config {
    Config { depth: Default::default() }
}
