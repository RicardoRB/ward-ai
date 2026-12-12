fn seal(bytes: [u8; 12], counter: u8) {
    let text = "Nonce::assume_unique_for_key([0u8; 12])";
    // Nonce::try_assume_unique_for_key(b"unique nonce")
    let first = Nonce::assume_unique_for_key(bytes);
    let second = Nonce::try_assume_unique_for_key(&bytes);
    let third = Nonce::assume_unique_for_key([counter; 12]);
    let _ = (text, first, second, third);
}
