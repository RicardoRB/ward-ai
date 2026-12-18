use axum::extract::Json;

async fn find(users: Collection<Document>, Json(text): Json<String>) {
    let filter: Document = serde_json::from_str(&text).unwrap();
    users.find_one(filter).await.unwrap();
}
