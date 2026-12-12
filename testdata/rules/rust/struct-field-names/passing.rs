pub struct Settings {
    name: String,
    email: String,
    age: u32,
}

pub struct Mixed {
    user_name: String,
    host_name: String,
    port: u32,
}

pub struct Pair {
    user_name: String,
    user_email: String,
}

pub fn text() -> &'static str {
    // struct Config { config_path: String, verbose: bool }
    "struct Config { config_path: String, verbose: bool }"
}
