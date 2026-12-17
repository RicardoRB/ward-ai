fn count(limit: u32) {
    for i in 0..10 {
        let _ = i;
    }
    for i in 0..=limit {
        let _ = i;
    }
    let text = "for i in 0.. { break; }";
    // for i in 0.. { break; }
    let _ = text;
    for (i, item) in [1, 2].iter().enumerate() {
        let _ = (i, item);
    }
}
