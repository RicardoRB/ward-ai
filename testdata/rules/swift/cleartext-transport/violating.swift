func build() {
    var components = URLComponents()
    components.scheme = "http"
    let connection = NWConnection(host: "example.com", port: 80, using: .tcp)
    let other = NWConnection(to: endpoint, using: .tcp)
}
