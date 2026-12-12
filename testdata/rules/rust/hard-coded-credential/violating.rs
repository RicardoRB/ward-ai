fn call(client: &Client) {
    client.get("https://example.org").bearer_auth("tok-12345").send();
    client.get("https://example.org").basic_auth("admin", Some("pa55word")).send();
}

fn mail() {
    let creds = Credentials::new("sender".to_owned(), "pa55word".to_owned());
    let _ = creds;
}
