enum Kind: String, Codable {
    case fooBar
    case plain
    case baz = "baz"
    case barBaz
}
enum Kind: Swift.String, Decodable { case notFine, b = "b" }
