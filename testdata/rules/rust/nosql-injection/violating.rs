async fn find(users: Collection<Document>) {
    let text = std::env::args().nth(1).unwrap();
    let filter: Document = serde_json::from_str(&text).unwrap();
    users.find_one(filter).await.unwrap();
    let update: Document = serde_json::from_str(&std::env::var("UPDATE").unwrap()).unwrap();
    users.update_one(doc! { "kind": "admin" }, update).await.unwrap();
}
