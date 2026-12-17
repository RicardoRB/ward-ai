fn read(token: &str, key: &DecodingKey) {
    let text = "dangerous::insecure_decode(token)";
    // dangerous::insecure_decode_claims(token)
    let first = jsonwebtoken::decode::<Claims>(token, key, &Validation::new(Algorithm::HS256));
    let _ = (text, first);
}
