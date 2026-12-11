pub struct Config {
    pub name: String,
    _private: (),
}

pub struct Other {
    _marker: (),
    pub size: u8,
}
