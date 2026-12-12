fn store(password: &str, user_pwd: &[u8]) {
    let a = Sha256::digest(password.as_bytes());
    let b = Sha512::digest(user_pwd);
}
