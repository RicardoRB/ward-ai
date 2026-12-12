use std::iter::Empty;

fn none() -> (Empty<u8>, Empty<u8>) {
    let a: Empty<u8> = std::iter::Empty::default();
    let b: Empty<u8> = Empty::default();
    (a, b)
}
