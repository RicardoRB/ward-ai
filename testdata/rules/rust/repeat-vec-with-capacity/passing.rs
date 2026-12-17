fn rows() {
    let a: Vec<Vec<u8>> = (0..4).map(|_| Vec::with_capacity(16)).collect();
    let b = vec![Vec::<u8>::new(); 4];
    let c = vec![0; 4];
    let text = "vec![Vec::with_capacity(16); 4]";
    // vec![Vec::with_capacity(16); 4]
    let _ = (a, b, c, text);
}
