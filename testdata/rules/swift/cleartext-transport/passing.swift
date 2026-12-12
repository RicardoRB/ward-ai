func build() {
    var components = URLComponents()
    components.scheme = "https"
    let connection = NWConnection(host: "example.com", port: 443, using: .tls)
    // components.scheme = "http"
    let note = "components.scheme = \"http\" NWConnection(to: e, using: .tcp)"
}
