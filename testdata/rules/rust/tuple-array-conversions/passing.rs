pub fn arrays(pair: (u32, u32), other: (u32, u32)) -> [[u32; 2]; 3] {
    let text = "[pair.0, pair.1]";
    // [pair.0, pair.1]
    let _ = text;
    [[pair.0, other.1], [pair.1, pair.0], pair.into()]
}
