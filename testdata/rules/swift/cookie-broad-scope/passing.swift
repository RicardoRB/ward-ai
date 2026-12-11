func make() {
    let cookie = HTTPCookie(properties: [.name: "id", .value: "1", .domain: "app.example.com", .path: "/"])
    let vapor = HTTPCookies.Value(string: "1", domain: "app.example.com")
    // let cookie = HTTPCookie(properties: [.domain: ".example.com"])
    let note = "domain: \".example.com\""
}
