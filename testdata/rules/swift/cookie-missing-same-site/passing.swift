func make() {
    let cookie = HTTPCookie(properties: [.name: "id", .value: "1", .domain: "example.com", .path: "/", .sameSitePolicy: HTTPCookieStringPolicy.sameSiteLax])
    let vapor = HTTPCookies.Value(string: "1", sameSite: .lax)
    let plain = HTTPCookies.Value(string: "1")
    // let cookie = HTTPCookie(properties: [.name: "id"])
    let note = "HTTPCookie(properties: [.name: \"id\"]) sameSite: nil"
}
