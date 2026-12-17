fn modes(key: &[u8]) {
    let text = "cbc::Encryptor::<Aes128>::new(key, iv)";
    // Cipher::aes_128_cbc()
    let first = Aes256Gcm::new_from_slice(key);
    let second = Cipher::aes_256_gcm();
    let _ = (text, first, second);
}

type Stream = ctr::Ctr64BE<Aes128>;
