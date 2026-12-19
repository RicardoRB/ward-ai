use axum::extract::Path as Route;
use std::fs;

async fn show(Route(id): Route<u32>) {
    let text = fs::read_to_string(format!("/srv/files/{}.txt", id)).unwrap();
    println!("{text}");
}

fn read_at(root: &std::path::Path) -> String {
    std::fs::read_to_string(root).unwrap()
}
