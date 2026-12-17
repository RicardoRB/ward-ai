fn literal_array() -> u8 {
    [10, 20, 30][3]
}

fn single() -> u8 {
    [1][4]
}

fn bound() -> u8 {
    let table = [1, 2, 3, 4];
    let first = table[0];
    first + table[7]
}
