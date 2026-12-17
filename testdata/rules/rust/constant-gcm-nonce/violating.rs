fn seal() {
    let first = Nonce::assume_unique_for_key([0u8; 12]);
    let second = aead::Nonce::assume_unique_for_key([1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12]);
    let third = Nonce::try_assume_unique_for_key(&[0u8; 12]);
    let fourth = Nonce::try_assume_unique_for_key(b"unique nonce");
}
