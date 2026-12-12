pub fn digests(data: &[u8]) {
    let text = "md5::compute(data)";
    // Sha1::new()
    let _ = text;
    let mut hasher = Sha256::new();
    let _ = (&mut hasher, data);
}
