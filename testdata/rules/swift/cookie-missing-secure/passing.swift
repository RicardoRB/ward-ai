func make() {
    let cookie = HTTPCookie(properties: [.name: "id", .value: "1", .domain: "example.com", .path: "/", .secure: "TRUE"])
    let vapor = HTTPCookies.Value(string: "1", isSecure: true, isHTTPOnly: true)
    // let cookie = HTTPCookie(properties: [.name: "id"])
    let note = "HTTPCookie(properties: [.name: \"id\"])"
}

func markedLater(out: Jar) {
    var session = HTTPCookies.Value(string: "1")
    session.isHTTPOnly = true
    let age = 60
    session.maxAge = age
    session.isSecure = true
    out.add(session)
}
