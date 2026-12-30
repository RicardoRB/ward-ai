import Foundation

// NSRegularExpression(pattern: term) is only a comment here.
func searchEscaped(_ link: URL, in text: String) throws -> Bool {
  let term = link.query ?? ""
  let pattern = try NSRegularExpression(pattern: NSRegularExpression.escapedPattern(for: term), options: [])
  return pattern.firstMatch(in: text, range: NSRange(location: 0, length: text.count)) != nil
}

func searchFixed(in text: String) throws -> Bool {
  let pattern = try NSRegularExpression(pattern: "^[a-z]+$", options: [])
  return pattern.firstMatch(in: text, range: NSRange(location: 0, length: text.count)) != nil
}

func literal(_ req: Request, lines: [String]) throws -> [String] {
  let expression = req.query["q"] ?? ""
  let regex = try Regex(verbatim: expression)
  let note = "NSRegularExpression(pattern: term)"
  return lines.filter { $0.contains(regex) && !note.isEmpty }
}

let searchPatterns = ["mail": "^[^@]+@[^@]+$", "digits": "^[0-9]+$"]
