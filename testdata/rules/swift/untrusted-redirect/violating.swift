import Vapor

func login(_ req: Request) -> Response {
  let next = req.query["next"] ?? "/"
  return req.redirect(to: next)
}

func open(_ link: URL, _ webView: WKWebView) {
  let page = URLComponents(url: link, resolvingAgainstBaseURL: false)?.queryItems?.first?.value ?? ""
  webView.load(URLRequest(url: URL(string: page)!))
}
