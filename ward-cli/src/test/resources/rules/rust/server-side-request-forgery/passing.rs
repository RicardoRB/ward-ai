async fn fetch(Query(params): Query<Target>) {
    let url = format!("https://api.example.com/items/{}", 7);
    reqwest::get(url).await.unwrap();
}

async fn fixed(State(state): State<AppState>) {
    let client = reqwest::Client::new();
    client.get("https://api.example.com/status").send().await.unwrap();
}

async fn lookup(Query(params): Query<Target>, headers: HeaderMap) {
    let table = std::collections::HashMap::<String, String>::new();
    table.get(&params.url);
}

async fn numeric(Path(id): Path<u32>) {
    reqwest::get(format!("https://api.example.com/{id}")).await.unwrap();
}
