fn modes(key: &[u8], iv: &[u8]) {
    let first = cbc::Encryptor::<Aes128>::new(key.into(), iv.into());
    let second = Cipher::aes_256_cbc();
    let _ = (first, second);
}

type Block = cbc::Decryptor<Aes128>;
