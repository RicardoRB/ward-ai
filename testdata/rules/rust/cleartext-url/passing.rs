async fn fetch(client: &Client) {
    client.get("https://api.example.com/data").send().await.unwrap();
    client.get("http://localhost:8080/data").send().await.unwrap();
    reqwest::get("http://127.0.0.1/other").await.unwrap();
}

// client.get("http://api.example.com/data")
const NOTE: &str = "client.get(\"http://api.example.com/data\")";
