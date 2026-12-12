fn none() -> impl Iterator<Item = u8> {
    let _first = std::iter::empty::<u8>();
    let _second: Vec<u8> = Vec::default();
    let note = "Empty::default()";
    // Empty::default()
    let _ = note;
    std::iter::empty()
}
