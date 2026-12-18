fn run() {
    let user = std::env::args().nth(1).unwrap();
    log::info!("login by {}", user);
    let note = std::env::var("NOTE").unwrap();
    tracing::warn!("note {note}");
    let who = std::env::args().nth(2).unwrap();
    tracing::error!(user = %who, "failed");
}
