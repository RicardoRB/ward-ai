struct Key {
    var hashValue: Int { 0 }
}
extension Key {
    public var hashValue: Swift.Int { 1 }
}
enum Kind {
    case one
    var hashValue: Int { 2 }
}
