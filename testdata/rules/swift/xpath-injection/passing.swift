import Foundation

// document.nodes(forXPath: path) is only a comment here.
func findAll(in document: XMLDocument) throws -> [XMLNode] {
  try document.nodes(forXPath: "//user")
}

func findByIndex(_ link: URL, in document: XMLDocument) throws -> [XMLNode] {
  let raw = link.query ?? ""
  let index = Int(raw) ?? 1
  return try document.nodes(forXPath: "//user[\(index)]")
}

func describe(_ link: URL) -> String {
  let path = link.query ?? ""
  return "document.nodes(forXPath: path)" + path
}

let userPaths = ["all": "//user", "admins": "//user[@admin='yes']"]

func findListed(_ link: URL, in document: XMLDocument) throws -> [XMLNode] {
  let kind = link.query ?? ""
  return try document.nodes(forXPath: userPaths[kind] ?? "//user")
}

func findByNumber(_ link: URL, in document: XMLDocument) throws -> [XMLNode] {
  let raw = link.query ?? ""
  guard raw.allSatisfy(\.isNumber) else { return [] }
  return try document.nodes(forXPath: "//user[\(raw)]")
}

func findNamed(_ link: URL, in document: XMLDocument) throws -> [XMLNode] {
  let name = link.query ?? ""
  if name == "ann" { return try document.nodes(forXPath: "//user[@name='\(name)']") }
  return []
}
