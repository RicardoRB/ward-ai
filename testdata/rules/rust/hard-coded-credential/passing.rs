fn call(client: &Client, token: &str, password: String) {
    client.get("https://example.org").bearer_auth(token).send();
    client.get("https://example.org").basic_auth("admin", Some(password)).send();
    client.get("https://example.org").basic_auth("admin", None::<String>).send();
}

fn mail(password: String) {
    let creds = Credentials::new("sender".to_owned(), password);
    let _ = creds;
}

fn notes() {
    let note = "x.bearer_auth(\"tok\")";
    // x.bearer_auth("tok")
    let _ = note;
}
