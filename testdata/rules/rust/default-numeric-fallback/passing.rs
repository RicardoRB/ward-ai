pub fn typed() -> f64 {
    let count: i32 = 10;
    let ratio = 2.5_f64;
    let size = 4usize;
    let name = "let a = 1;";
    // let b = 2;
    f64::from(count) * ratio + size as f64 + name.len() as f64
}
