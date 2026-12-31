import Foundation

func search(_ link: URL, in text: String) throws -> Bool {
  let term = URLComponents(url: link, resolvingAgainstBaseURL: false)?.queryItems?.first?.value ?? ""
  let pattern = try NSRegularExpression(pattern: term, options: [])
  return pattern.firstMatch(in: text, range: NSRange(location: 0, length: text.count)) != nil
}

func filter(_ req: Request, lines: [String]) throws -> [String] {
  let expression = req.query["q"] ?? ""
  let regex = try Regex(expression)
  return lines.filter { $0.contains(regex) }
}

func lettersOfAnyScript(_ link: URL) throws -> NSRegularExpression {
  let term = link.query ?? ""
  guard term.allSatisfy({ $0.isLetter || $0.isNumber }) else { throw URLError(.badURL) }
  return try NSRegularExpression(pattern: term, options: [])
}

func punctuationToo(_ link: URL) throws -> NSRegularExpression {
  let term = link.query ?? ""
  guard term.allSatisfy({ $0.isASCII }) else { throw URLError(.badURL) }
  return try NSRegularExpression(pattern: term, options: [])
}

func tableOfRequest(_ link: URL) throws -> NSRegularExpression {
  let term = link.query ?? ""
  let patterns = ["mail": "@", "own": term]
  return try NSRegularExpression(pattern: patterns["own"] ?? "^$", options: [])
}

func asciiOnlyForDigits(_ link: URL) throws -> NSRegularExpression {
  let term = link.query ?? ""
  guard term.allSatisfy({ $0.isASCII && $0.isNumber || $0.isLetter }) else { throw URLError(.badURL) }
  return try NSRegularExpression(pattern: term, options: [])
}
