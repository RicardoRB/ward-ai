async fn fetch() {
    let target = std::env::var("TARGET").unwrap();
    let body = reqwest::get(&target).await.unwrap();
    drop(body);
}
