func make() {
    let cookie = HTTPCookie(properties: [.name: "id", .value: "1", .domain: "example.com", .path: "/"])
    let vapor = HTTPCookies.Value(string: "1", isHTTPOnly: true)
}

func later(out: Jar, flag: Bool) {
    var one = HTTPCookies.Value(string: "1")
    if flag { one.isSecure = true }
    out.add(one)
    var two = HTTPCookies.Value(string: "2")
    out.add(two)
    two.isSecure = true
    var three = HTTPCookies.Value(string: "3")
    three.isSecure = flag
    out.add(three)
    var four = HTTPCookies.Value(string: "4")
    four.isSecure = true
    if flag { four.isSecure = false }
    var five = HTTPCookies.Value(string: "5")
    five.isSecure = true
    five.isSecure = false
    var six = HTTPCookies.Value(string: "6")
    log("\(six)")
    six.isSecure = true
    var seven = HTTPCookies.Value(string: "7")
    seven.isSecure = true
    weaken(&seven)
    out.add(HTTPCookies.Value(string: "8"))
    var nine = HTTPCookies.Value(string: "9")
}
