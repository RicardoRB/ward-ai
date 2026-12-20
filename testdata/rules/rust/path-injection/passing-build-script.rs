use std::env;
use std::fs;
use std::path::PathBuf;

fn main() {
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    fs::write(out.join("generated.rs"), "pub const N: u8 = 1;").unwrap();
    let extra = env::var("EXTRA_FILE").unwrap();
    let text = fs::read_to_string(extra).unwrap();
    println!("cargo:warning={}", text.len());
}
