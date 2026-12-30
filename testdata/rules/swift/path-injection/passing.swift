import Foundation

func readSafely(_ url: URL, base: URL) -> Data? {
  let name = URLComponents(url: url, resolvingAgainstBaseURL: false)?.queryItems?.first?.value ?? ""
  let file = base.appendingPathComponent(URL(fileURLWithPath: name).lastPathComponent)
  return FileManager.default.contents(atPath: file.path)
}

func readFixed(base: URL) -> Data? {
  let file = base.appendingPathComponent("settings.json")
  return FileManager.default.contents(atPath: file.path)
}

func printOnly(_ url: URL) {
  let name = url.query ?? ""
  print(name)
}

func removeCache(_ url: URL) throws {
  let raw = url.query ?? ""
  let age = Int(raw) ?? 0
  try FileManager.default.removeItem(atPath: "/var/cache/entry-\(age)")
}

func readListed(_ url: URL) -> Data? {
  let name = url.query ?? ""
  guard ["a.txt", "b.txt"].contains(name) else { return nil }
  return FileManager.default.contents(atPath: "/var/data/" + name)
}

func readWord(_ url: URL) -> Data? {
  let name = url.query ?? ""
  guard name.allSatisfy({ $0.isLetter || $0.isNumber }) else { return nil }
  return FileManager.default.contents(atPath: "/var/data/" + name)
}

func readPlain(_ url: URL) -> Data? {
  let name = url.query ?? ""
  if name.contains("/") || name.contains("..") { return nil }
  return FileManager.default.contents(atPath: "/var/data/" + name)
}
