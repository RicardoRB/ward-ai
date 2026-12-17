fn state(shared: &Mutex<Shared>) {
    let kind = shared.lock().unwrap().kind();
    match kind {
        Kind::A => work(),
        Kind::B => rest(),
    }
}

fn plain(value: Option<u8>) {
    match value.unwrap() {
        1 => work(),
        _ => rest(),
    }
}

fn read(file: &mut File, buffer: &mut [u8]) {
    match file.read(buffer).unwrap().count_ones() {
        0 => work(),
        _ => rest(),
    }
}

// match shared.lock().unwrap().kind() { } in a comment
const NOTE: &str = "match shared.lock().unwrap().kind() { }";
