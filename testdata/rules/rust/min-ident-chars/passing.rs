fn mix(value: u32, count: u32) -> u32 {
    let i = value + count;
    let n = i * 2;
    let total = [1, 2].iter().map(|x| x + n).sum::<u32>();
    let note = "let a = 1;";
    // let a = 1;
    total + note.len() as u32
}
