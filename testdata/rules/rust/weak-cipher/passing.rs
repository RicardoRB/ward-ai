pub fn ciphers(key: &[u8]) {
    let text = "Des::new_from_slice(key)";
    // Cipher::rc4()
    let _ = text;
    let first = Aes256Gcm::new_from_slice(key);
    let second = Cipher::aes_256_gcm();
    let _ = (first, second);
}
