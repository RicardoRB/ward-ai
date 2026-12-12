pub fn modes(key: &[u8]) {
    let text = "ecb::Encryptor::<Aes128>::new(key)";
    // Cipher::aes_128_ecb()
    let _ = text;
    let first = cbc::Encryptor::<Aes128>::new(key.into(), key.into());
    let second = Cipher::aes_128_cbc();
    let _ = (first, second);
}
