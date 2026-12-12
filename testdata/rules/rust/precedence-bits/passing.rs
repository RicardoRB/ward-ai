fn bits(a: u32, b: u32, c: u32) -> u32 {
    let first = a & (b << 2);
    let second = (a << 2) | c;
    let third = a & b | c;
    let fourth = a << 2;
    let note = "a & b << 2";
    // a & b << 2
    first + second + third + fourth + note.len() as u32
}
