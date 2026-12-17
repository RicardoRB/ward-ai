fn encrypt(key: [u8; 16]) {
    let a = Aes128CbcEnc::new(&key.into(), &[0u8; 16].into());
    let b = Aes128CbcEnc::new_from_slices(&key, b"0123456789abcdef");
}
