fn literal_array() -> u8 {
    [10, 20, 30][2]
}

fn by_variable(index: usize) -> u8 {
    [10, 20, 30][index]
}

fn bound() -> u8 {
    let table = [1, 2, 3, 4];
    table[3]
}

fn vector() -> u8 {
    let table = vec![1, 2];
    table[5]
}

fn text() {
    let note = "[1, 2, 3][5]";
    // let t = [1, 2, 3]; t[9]
    let _ = note;
}
