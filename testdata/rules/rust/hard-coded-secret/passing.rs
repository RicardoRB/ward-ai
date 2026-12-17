fn sign() {
    let secret = std::env::var("SECRET").unwrap();
    let secret_name = "SECRET";
    let _ = (secret, secret_name);
}

fn notes() {
    let note = "let secret = \"abc\";";
    // let secret = "abc";
    let _ = note;
}
