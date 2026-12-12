fn keys() {
    let first = Rsa::generate(1024);
    let second = Rsa::generate(512_u32);
    let third = Rsa::generate_with_e(1536, &e);
}
