pub fn modes(key: &[u8]) {
    let first = ecb::Encryptor::<Aes128>::new(key.into());
    let second = Cipher::aes_128_ecb();
    let _ = (first, second);
}

type Block = ecb::Decryptor<Aes128>;
