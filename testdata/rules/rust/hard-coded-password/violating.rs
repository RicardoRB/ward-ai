const DB_PASSWORD: &str = "hunter2";

struct Config {
    password: String,
}

fn build() -> Config {
    let admin_password = "s3cret-pass";
    let _ = admin_password;
    Config { password: "letmein".to_string() }
}
