struct Config {
    password: String,
}

fn build() -> Config {
    let password = std::env::var("DB_PASSWORD").unwrap();
    let password_label = "Password";
    let empty_password = "";
    let _ = (password_label, empty_password);
    Config { password }
}

fn notes() {
    let note = "let password = \"hunter2\";";
    // let password = "hunter2";
    let _ = note;
}
