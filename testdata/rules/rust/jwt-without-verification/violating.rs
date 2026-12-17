fn read(token: &str) {
    let first = jsonwebtoken::dangerous::insecure_decode::<Claims>(token);
    let second = dangerous::insecure_decode_claims::<Claims>(token);
}
