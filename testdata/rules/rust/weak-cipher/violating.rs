pub fn ciphers(key: &[u8]) {
    let first = Des::new_from_slice(key);
    let second = Cipher::rc4();
    let _ = (first, second);
}
