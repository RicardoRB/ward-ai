pub fn split(count: u32, parts: u32) -> u32 {
    let half = count / 2;
    let each = 100 / parts;
    let mut rest = count;
    rest /= 4;
    half + each + rest
}
