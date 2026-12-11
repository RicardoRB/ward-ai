func make() {
    let cookie = HTTPCookie(properties: [.name: "id", .value: "1", .domain: "example.com", .path: "/"])
    let vapor = HTTPCookies.Value(string: "1", sameSite: nil)
    let none = HTTPCookies.Value(string: "1", sameSite: .none)
}
