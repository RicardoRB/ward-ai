import Foundation

func forward(_ link: URL, request: URLRequest) -> URLRequest {
  var copy: URLRequest = request
  let agent = URLComponents(url: link, resolvingAgainstBaseURL: false)?.queryItems?.first?.value ?? ""
  copy.setValue(agent, forHTTPHeaderField: "User-Agent")
  return copy
}

func respond(_ req: Request, _ res: Response) {
  let lang = req.query["lang"] ?? ""
  res.headers.replaceOrAdd(name: "Content-Language", value: lang)
}

func cookieName(_ link: URL, _ res: Response) {
  let name = link.query ?? ""
  res.headers.add(name: name, value: "1")
}
