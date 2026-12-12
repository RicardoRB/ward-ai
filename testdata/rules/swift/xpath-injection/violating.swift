import Foundation

func find(_ link: URL, in document: XMLDocument) throws -> [XMLNode] {
  let name = URLComponents(url: link, resolvingAgainstBaseURL: false)?.queryItems?.first?.value ?? ""
  return try document.nodes(forXPath: "//user[@name='" + name + "']")
}

func select(_ link: URL, root: XMLElement) throws -> [XMLNode] {
  let path = link.query ?? ""
  return try root.nodes(forXPath: path)
}
