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
