import Foundation

func endpoints() {
    let api = URL(string: "https://api.example.com/v1/items")
    let local = URL(string: "http://localhost:8080/health")
    _ = (api, local)
}
/// let sample = URL(string: "http://api.example.com/v1/items")
// let other = URL(string: "http://example.com/login")
