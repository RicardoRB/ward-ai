fn zeroes(count: usize) -> Vec<u8> {
    vec![0; count]
}

fn other_length(count: usize, extra: usize) -> Vec<u8> {
    let mut data = Vec::with_capacity(count);
    data.resize(extra, 0);
    data
}

fn other_value(count: usize) -> Vec<u8> {
    let mut data = Vec::with_capacity(count);
    data.resize(count, 7);
    data
}

fn notes() {
    let note = "let mut v = Vec::with_capacity(n); v.resize(n, 0);";
    // let mut v = Vec::with_capacity(n); v.resize(n, 0);
    let _ = note;
}
