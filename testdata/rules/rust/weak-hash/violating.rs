pub fn digests(data: &[u8]) {
    let first = md5::compute(data);
    let mut hasher = Sha1::new();
    let _ = (first, &mut hasher);
}
