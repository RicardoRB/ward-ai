import Foundation

// copy.setValue(agent, forHTTPHeaderField: "User-Agent") is only a comment here.
func forwardFixed(request: URLRequest) -> URLRequest {
  var copy: URLRequest = request
  copy.setValue("ward", forHTTPHeaderField: "User-Agent")
  return copy
}

func respondCounted(_ link: URL, _ res: Response) {
  let raw = link.query ?? ""
  let count = Int(raw) ?? 0
  res.headers.add(name: "X-Count", value: "\(count)")
  let note = "res.headers.add(name: raw, value: raw)"
  _ = note
}
