func make() {
    let a = HTTPCookies.Value(string: "1", isSecure: true, isHTTPOnly: true)
    let b = HTTPCookies.Value(string: "1")
    // let c = HTTPCookies.Value(string: "1", isSecure: false)
    let note = "isSecure: false, isHTTPOnly: false"
}
