pub struct Config {
    pub name: String,
}

struct Hidden {
    pub name: String,
    _private: (),
}

pub struct Marker {
    _private: (),
}

pub struct Typed {
    pub name: String,
    _private: u8,
}

// pub struct C { pub a: u8, _p: () }
pub const TEXT: &str = "pub struct C { pub a: u8, _p: () }";
