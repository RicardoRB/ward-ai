use axum::extract::Path;

async fn find(users: Collection<Document>, Path(id): Path<u32>) {
    users.find_one(doc! { "id": id }).await.unwrap();
}
