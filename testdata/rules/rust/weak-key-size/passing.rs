fn keys(bits: u32) {
    let text = "Rsa::generate(1024)";
    // Rsa::generate(512)
    let first = Rsa::generate(2048);
    let second = Rsa::generate(4096);
    let third = Rsa::generate(bits);
    let _ = (text, first, second, third);
}
