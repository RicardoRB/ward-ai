import Foundation

func order(_ link: URL) throws -> XMLDocument {
  let name = URLComponents(url: link, resolvingAgainstBaseURL: false)?.queryItems?.first?.value ?? ""
  return try XMLDocument(xmlString: "<order><name>" + name + "</name></order>", options: [])
}

func element(_ req: Request) throws -> XMLElement {
  let note = req.query.get("note") ?? ""
  return try XMLElement(xmlString: "<note>\(note)</note>")
}

func CFXMLEscape(_ text: String) -> String { text }

func escapedAndRaw(_ req: Request) throws -> XMLElement {
  let note = req.query.get("note") ?? ""
  let safe = CFXMLCreateStringByEscapingEntities(nil, note as CFString, nil) as String
  return try XMLElement(xmlString: "<note title='\(safe)'>\(note)</note>")
}

func ownEscaper(_ req: Request) throws -> XMLElement {
  let note = req.query.get("note") ?? ""
  let safe = CFXMLEscape(note)
  return try XMLElement(xmlString: "<note>\(safe)</note>")
}
