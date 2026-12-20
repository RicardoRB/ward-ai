use std::env;
use std::fs;

fn main() {
    let path = env::args().nth(1).expect("path");
    let text = fs::read_to_string(&path).unwrap();
    println!("{text}");
}
