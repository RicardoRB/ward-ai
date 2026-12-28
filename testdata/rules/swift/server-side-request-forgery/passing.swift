import Foundation

// URLSession.shared.dataTask(with: URL(string: target)!) is only a comment here.
func fetchFixed() {
  let task = URLSession.shared.dataTask(with: URL(string: "https://api.example.com/items")!) { _, _, _ in }
  task.resume()
}

func fetchById(_ link: URL) async throws -> Data {
  let raw = link.query ?? ""
  let id = Int(raw) ?? 0
  let (data, _) = try await URLSession.shared.data(from: URL(string: "https://api.example.com/items/\(id)")!)
  return data
}

func describe(_ link: URL) -> String {
  let target = link.query ?? ""
  let note = "URLSession.shared.dataTask(with: URL(string: target)!)"
  return note + target
}

func upstream(_ req: Request) async throws {
  _ = try await req.client.get(URI(string: "https://internal.example.com/health"))
}

// a resource of the application's own bundle is a file, not a request
func readResource(_ link: URL) throws -> Data {
  let name = link.query ?? ""
  let shipped = Bundle.main.url(forResource: name, withExtension: "json")!
  let packaged = Bundle.module.url(forResource: name, withExtension: "json")!
  return try Data(contentsOf: shipped) + Data(contentsOf: packaged)
}
