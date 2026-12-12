fn store(password: &str, file: &[u8]) {
    let a = Sha256::digest(file);
    let b = argon2::hash_encoded(password.as_bytes(), b"salt", &config);
}

// Sha256::digest(password) in a comment
const NOTE: &str = "Sha256::digest(password)";
