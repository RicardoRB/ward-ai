func make() {
    let cookie = HTTPCookie(properties: [.name: "id", .value: "1", .domain: "example.com", .path: "/", .secure: "TRUE"])
    let vapor = HTTPCookies.Value(string: "1", isSecure: true, isHTTPOnly: true)
    let off = HTTPCookies.Value(string: "1", isSecure: false)
    // let cookie = HTTPCookie(properties: [.name: "id"])
    let note = "HTTPCookie(properties: [.name: \"id\"])"
}
