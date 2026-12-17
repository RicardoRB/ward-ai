fn boxes() {
    let a: Vec<Box<u32>> = Vec::new();
    let b: Vec<Box<String>> = Vec::new();
    let _ = (a, b);
}
