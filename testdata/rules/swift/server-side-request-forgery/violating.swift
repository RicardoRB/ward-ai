import Foundation

func fetch(_ link: URL) {
  let target = URLComponents(url: link, resolvingAgainstBaseURL: false)?.queryItems?.first?.value ?? ""
  let task = URLSession.shared.dataTask(with: URL(string: target)!) { _, _, _ in }
  task.resume()
}

func download(_ link: URL) async throws -> Data {
  let address = link.query ?? ""
  let (data, _) = try await URLSession.shared.data(from: URL(string: address)!)
  return data
}

func proxy(_ req: Request) async throws {
  let upstream = req.query["url"] ?? ""
  _ = try await req.client.get(URI(string: upstream))
}

func read(_ link: URL) throws -> Data {
  let remote = link.fragment ?? ""
  return try Data(contentsOf: URL(string: remote)!)
}
