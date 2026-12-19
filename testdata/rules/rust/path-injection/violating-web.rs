use axum::extract::Query;
use std::fs;
use std::path::Path;

async fn show(Query(params): Query<File>) {
    let text = fs::read_to_string(Path::new("/srv/files").join(&params.name)).unwrap();
    println!("{text}");
}
