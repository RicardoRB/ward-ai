// The person who starts the program owns its command line and its environment: with the default
// min-confidence these flows are not reported (options.toml shows them at "possible").
use std::fs;
use std::fs::File;
use std::path::Path;

fn show() {
    let name = std::env::args().nth(1).unwrap();
    let text = fs::read_to_string(Path::new("/srv/files").join(&name)).unwrap();
    println!("{text}");
}

fn open_raw() {
    let name = std::env::args_os().nth(1).unwrap();
    File::open(name).unwrap();
}

fn from_environment() {
    let file = std::env::var("FILE").unwrap();
    File::open(format!("/srv/data/{}", file)).unwrap();
}

fn from_raw_environment() {
    let file = std::env::var_os("FILE").unwrap();
    fs::remove_file(file).unwrap();
}
