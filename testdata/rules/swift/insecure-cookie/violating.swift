func make() {
    let a = HTTPCookies.Value(string: "1", isSecure: false, isHTTPOnly: true)
    let b = HTTPCookies.Value(string: "1", isSecure: true, isHTTPOnly: false)
}
