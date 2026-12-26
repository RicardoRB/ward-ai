import Foundation

func order(_ link: URL) throws -> XMLDocument {
  let name = URLComponents(url: link, resolvingAgainstBaseURL: false)?.queryItems?.first?.value ?? ""
  return try XMLDocument(xmlString: "<order><name>" + name + "</name></order>", options: [])
}

func element(_ req: Request) throws -> XMLElement {
  let note = req.query.get("note") ?? ""
  return try XMLElement(xmlString: "<note>\(note)</note>")
}
