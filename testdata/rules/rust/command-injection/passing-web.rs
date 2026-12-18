use axum::extract::Path;
use std::process::Command;

async fn run(Path(id): Path<u32>) {
    Command::new("convert").arg(id.to_string()).status().unwrap();
}
