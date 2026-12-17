import Foundation

func endpoints() {
    let api = URL(string: "https://api.example.com/v1/items")
    let local = URL(string: "http://localhost:8080/health")
    let reserved = URL(string: "http://example.com/login")
    let sub = URL(string: "http://api.example.org/v1")
    let android = URL(string: "http://10.0.2.2:8080/")
    _ = (api, local, reserved, sub, android)
}
/// let sample = URL(string: "http://api.example.com/v1/items")
// let other = URL(string: "http://example.com/login")
