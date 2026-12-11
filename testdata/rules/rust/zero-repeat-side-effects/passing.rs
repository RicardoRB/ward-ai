fn empty() {
    let a = [0; 0];
    let b = vec![make(); 3];
    let c = vec![1; 0];
    let text = "vec![make(); 0]";
    // vec![make(); 0]
    let _ = (a, b, c, text);
}
