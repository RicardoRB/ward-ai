fn layers() {
    let first = CorsLayer::permissive();
    let second = Cors::permissive();
    let third = CorsLayer::new().allow_origin(Any);
    let fourth = Cors::default().allow_any_origin();
}
