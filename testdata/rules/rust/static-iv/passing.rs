fn encrypt(key: [u8; 16], iv: [u8; 16]) {
    let a = Aes128CbcEnc::new(&key.into(), &iv.into());
    let b = Aes128CbcEnc::new_from_slices(&key, &iv);
    let c = Other::new(&key.into(), &[0u8; 16].into());
}

// Aes128CbcEnc::new(&key.into(), &[0u8; 16].into()) in a comment
const NOTE: &str = "Aes128CbcEnc::new(&key.into(), &[0u8; 16].into())";
