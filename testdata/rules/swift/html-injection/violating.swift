import WebKit

func show(_ link: URL, in webView: WKWebView) {
  let title = URLComponents(url: link, resolvingAgainstBaseURL: false)?.queryItems?.first?.value ?? ""
  webView.loadHTMLString("<h1>" + title + "</h1>", baseURL: nil)
}

func greet(_ req: Request, page: WKWebView) {
  let name = req.query.get("name") ?? ""
  page.loadHTMLString("<p>Hello \(name)</p>", baseURL: nil)
}
