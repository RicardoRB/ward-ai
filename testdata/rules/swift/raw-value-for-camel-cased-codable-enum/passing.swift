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
enum Level: Int, Codable { case low, veryHigh, other = -1 }
enum Ratio: Double, Encodable { case half, twoThirds }
enum Word: Codable { case plainText(String), URL }
enum SHOUT: String, Codable { case ALL }
