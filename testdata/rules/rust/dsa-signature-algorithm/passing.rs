fn keys() {
    let text = "dsa::SigningKey::generate(rng)";
    // Dsa::generate(2048)
    let first = Rsa::generate(2048);
    let second = SigningKey::random(&mut rng);
    let _ = (text, first, second);
}
