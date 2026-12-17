fn boxes() {
    let a: Vec<Box<dyn Fn()>> = Vec::new();
    let b: Vec<Box<[u8]>> = Vec::new();
    let c: Vec<u32> = Vec::new();
    let d: Box<Vec<u32>> = Box::new(Vec::new());
    let text = "Vec<Box<u32>>";
    // Vec<Box<u32>>
    let _ = (a, b, c, d, text);
}
