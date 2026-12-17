enum Kind: String, Codable {
    case fooBar = "foo_bar"
    case plain
}

enum Other: String {
    case fooBar
}

enum Mixed: Int, Codable {
    case first
}

// case fooBar in a comment
let note = "case fooBar"
