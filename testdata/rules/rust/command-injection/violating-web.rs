use axum::extract::Json;
use std::process::Command;

async fn run(Json(body): Json<Job>) {
    Command::new(body.program).status().unwrap();
}
