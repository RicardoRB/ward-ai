const TIMEOUT: u64 = 86400 * 7;
static LIMITS: [u32; 3] = [30, 40, 50];

enum Level {
    Low = 5,
    High = 9,
}

#[repr(align(64))]
struct Aligned(u8);

fn common(x: i64) -> i64 {
    x * 2 + 1 - 0 + 10 / 100 - 1000
}

fn spelled(x: u64) -> u64 {
    x + 0x0 + 0b1 + 1_000u64 + 100u32 as u64 + 0o2
}

fn floats(x: f64) -> f64 {
    x * 2.0 + 1.0 - 0.0 + 10.0 + 100.0 + 1e3 + 1000f64
}

fn negated_common(x: i32) -> i32 {
    x + -1
}

fn named(x: u32) -> u32 {
    let width = 80;
    let ratio = -0.75;
    let _ = ratio;
    x + width
}

fn array_lengths() -> [u8; 32] {
    let buffer: [u8; 4096] = [0; 4096];
    let _ = buffer;
    [0; 32]
}

fn tuple_index(pair: (u8, u8)) -> u8 {
    pair.0 + pair.1
}

fn patterns(code: u16) -> u8 {
    match code {
        200..=299 => 1,
        404 => 2,
        _ => 0,
    }
}

fn text() -> &'static str {
    // the limit is 4096 bytes
    "the limit is 4096 bytes"
}

macro_rules! sizes {
    () => {
        4096
    };
}

fn token_trees() -> usize {
    sizes!()
}

#[derive(Debug)]
#[rustfmt::skip]
struct Attributed(u8);

#[test]
fn a_test() {
    assert_eq!(6 * 7, 42);
}

#[tokio::test]
async fn an_async_test() {
    assert_eq!(6 * 7, 42);
}

#[cfg(test)]
mod tests {
    fn helper() -> u32 {
        6 * 7
    }

    #[test]
    fn inside() {
        assert_eq!(helper(), 42);
    }
}

#[cfg(all(test, unix))]
fn only_in_tests() -> u32 {
    6 * 7
}

impl Aligned {
    const SIZE: usize = 64;
}

fn bits(x: u32) -> u32 {
    let mut y = (x >> 24) & 255 | 0xF0;
    y <<= 3;
    y ^= 7;
    y &= 0b0111_1111;
    y | 0o17
}

fn mode() -> u32 {
    0o666 + 0x7fff_ffff
}

fn widths(x: u64, bytes: usize) -> u64 {
    let digits = 64 - x.leading_zeros();
    let word = digits / 64;
    let bit = digits % 64;
    word as u64 + bit as u64 + (bytes * 8) as u64 + 127 - 63 + 16 + 32 + 128
}

fn positions(parts: &[u8], table: [[u8; 4]; 4]) -> u8 {
    parts[3] + parts[0] + table[2][3]
}

fn serialize<S: Serializer>(serializer: S) -> Result<S::Ok, S::Error> {
    let mut state = serializer.serialize_struct("Match", 5)?;
    let items = serializer.serialize_seq(Some(3))?;
    let pair = serializer.serialize_tuple(7)?;
    let variant = serializer.serialize_struct_variant("E", 0, "V", 4)?;
    let map = serializer.serialize_map(Some(9))?;
    let tuple = serializer.serialize_tuple_struct("T", 6)?;
    let tuple_variant = serializer.serialize_tuple_variant("E", 1, "W", 8)?;
    state.end()
}
