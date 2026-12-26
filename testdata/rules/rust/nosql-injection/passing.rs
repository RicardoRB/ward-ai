async fn find(users: Collection<Document>) {
    let name = std::env::args().nth(1).unwrap();
    users.find_one(doc! { "name": name }).await.unwrap();
    let age: i32 = std::env::args().nth(2).unwrap().parse().unwrap();
    users.delete_many(doc! { "age": age }).await.unwrap();
    users.count_documents(doc! {}).await.unwrap();
    let text = String::from("{\"kind\": \"admin\"}");
    let filter: Document = serde_json::from_str(&text).unwrap();
    users.find_one(filter).await.unwrap();
    let words = std::env::args().nth(3).unwrap();
    words.find("x");
}
