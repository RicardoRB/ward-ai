struct Builder;
struct Config;

impl Builder {
    fn new() -> Config {
        Config
    }
}

struct Pool;

impl Pool {
    pub fn new(size: usize) -> usize {
        size
    }
}
