pub fn fresh(n: usize) -> (Vec<u8>, String, Vec<u8>) {
    let a: Vec<u8> = Vec::new();
    let b = String::with_capacity(n);
    let c: Vec<u8> = Vec::with_capacity(1);
    (a, b, c)
}
