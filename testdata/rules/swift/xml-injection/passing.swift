import Foundation

func fixed() throws -> XMLDocument {
  try XMLDocument(xmlString: "<order><name>none</name></order>", options: [])
}

func escaped(_ link: URL) -> XMLElement {
  let name = URLComponents(url: link, resolvingAgainstBaseURL: false)?.queryItems?.first?.value ?? ""
  return XMLElement(name: "name", stringValue: name)
}

func counted(_ link: URL) throws -> XMLDocument {
  let raw = link.query ?? ""
  let count = Int(raw) ?? 0
  return try XMLDocument(xmlString: "<order><count>\(count)</count></order>", options: [])
}
