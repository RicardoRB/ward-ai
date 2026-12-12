async fn fetch() {
    let name = std::env::var("NAME").unwrap();
    let _ = name;
    let body = reqwest::get("https://example.org/status").await.unwrap();
    drop(body);
}
