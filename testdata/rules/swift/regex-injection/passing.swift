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

func tabled(_ link: URL) throws -> NSRegularExpression {
  let term = link.query ?? ""
  return try NSRegularExpression(pattern: searchPatterns[term] ?? "^$", options: [])
}

func listed(_ link: URL) throws -> NSRegularExpression {
  let term = link.query ?? ""
  guard ["cat", "dog"].contains(term) else { throw URLError(.badURL) }
  return try NSRegularExpression(pattern: term, options: [])
}

func plainWord(_ link: URL) throws -> NSRegularExpression {
  let term = link.query ?? ""
  guard term.allSatisfy({ $0.isASCII && ($0.isLetter || $0.isNumber) }) else { throw URLError(.badURL) }
  return try NSRegularExpression(pattern: term, options: [])
}

func onlyDigits(_ link: URL) throws -> NSRegularExpression {
  let term = link.query ?? ""
  let digits = term.filter { $0.isNumber }
  return try NSRegularExpression(pattern: "^\(digits)$", options: [])
}
