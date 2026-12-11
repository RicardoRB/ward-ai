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
