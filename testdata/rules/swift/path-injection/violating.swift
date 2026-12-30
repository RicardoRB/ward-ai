import Foundation

func read(_ url: URL, base: URL) -> Data? {
  let name = URLComponents(url: url, resolvingAgainstBaseURL: false)?.queryItems?.first?.value ?? ""
  let file = base.appendingPathComponent(name)
  return FileManager.default.contents(atPath: file.path)
}

func remove(_ req: Request) throws {
  let name = req.parameters.get("name") ?? ""
  try FileManager.default.removeItem(atPath: "/var/uploads/" + name)
}

func openHandle(_ url: URL) -> FileHandle? {
  let relative = url.query ?? ""
  let path = "/srv/files/\(relative)"
  return FileHandle(forReadingAtPath: path)
}

func load(_ url: URL) throws -> String {
  let name = URLComponents(url: url, resolvingAgainstBaseURL: false)?.query ?? ""
  return try String(contentsOfFile: "/srv/templates/" + name)
}

func onlyTheSlash(_ url: URL) -> Data? {
  let name = url.query ?? ""
  if name.contains("/") { return nil }
  return FileManager.default.contents(atPath: "/var/data/" + name)
}

func bothNeedNotHold(_ url: URL) -> Data? {
  let name = url.query ?? ""
  if name.contains("/") && name.contains("..") { return nil }
  return FileManager.default.contents(atPath: "/var/data/" + name)
}

func elementsOfAList(_ url: URL) -> Data? {
  let parts = (url.query ?? "").components(separatedBy: ",")
  if parts.contains("/") || parts.contains("..") { return nil }
  return FileManager.default.contents(atPath: "/var/data/" + parts.joined())
}

func dotsAreAllowed(_ url: URL) -> Data? {
  let name = url.query ?? ""
  guard name.allSatisfy({ $0.isLetter || $0.isPunctuation }) else { return nil }
  return FileManager.default.contents(atPath: "/var/data/" + name)
}
