use std::env;
use std::fs;
use std::fs::File;
use std::path::PathBuf;

fn main() {
    let path = env::args().nth(1).unwrap();
    let bytes = fs::read(&path).unwrap();
    println!("{}", bytes.len());
}

fn open_first() {
    let file = File::open(env::args_os().nth(1).unwrap()).unwrap();
    drop(file);
}

fn write_generated() {
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    fs::write(out.join("generated.rs"), "pub const N: u8 = 1;").unwrap();
}
