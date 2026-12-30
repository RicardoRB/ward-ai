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

func joinedThroughLet(_ url: URL, base: URL) -> Data? {
  let raw = url.query ?? ""
  guard !raw.contains("/"), !raw.contains("..") else { return nil }
  let folder = "/var/data"
  let joined = "\(raw).json"
  let file = base.appendingPathComponent(joined)
  return FileManager.default.contents(atPath: file.path) ?? FileManager.default.contents(atPath: URL(fileURLWithPath: "/var/data/\(raw)").path)
}

func twoProved(_ url: URL, other: URL) -> Data? {
  let raw = url.query ?? ""
  let kind = other.query ?? ""
  guard !raw.contains("/"), !raw.contains(".."), ["a", "b"].contains(kind) else { return nil }
  return FileManager.default.contents(atPath: "/var/data/\(kind)/\(raw)")
}
