func make() {
    let guarded = HTTPCookies.Value(string: "1", isHTTPOnly: true)
    let open = HTTPCookies.Value(string: "1", isHTTPOnly: false)
    // let plain = HTTPCookies.Value(string: "1")
    let note = "HTTPCookies.Value(string: \"1\")"
}
