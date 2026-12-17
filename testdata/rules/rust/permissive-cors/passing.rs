fn layers(origin: HeaderValue) {
    let text = "CorsLayer::permissive() allow_any_origin()";
    // Cors::permissive()
    let first = CorsLayer::new().allow_origin(origin);
    let second = Cors::default().allowed_origin("https://app.example");
    let third = CorsLayer::new().allow_methods(Any);
    let _ = (text, first, second, third);
}
