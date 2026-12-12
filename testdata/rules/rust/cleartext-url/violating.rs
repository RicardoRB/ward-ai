async fn fetch(client: &Client) {
    client.get("http://api.example.com/data").send().await.unwrap();
    reqwest::get("http://api.example.com/other").await.unwrap();
}
