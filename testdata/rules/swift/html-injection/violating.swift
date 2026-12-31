import WebKit

func show(_ link: URL, in webView: WKWebView) {
  let title = URLComponents(url: link, resolvingAgainstBaseURL: false)?.queryItems?.first?.value ?? ""
  webView.loadHTMLString("<h1>" + title + "</h1>", baseURL: nil)
}

func greet(_ req: Request, page: WKWebView) {
  let name = req.query.get("name") ?? ""
  page.loadHTMLString("<p>Hello \(name)</p>", baseURL: nil)
}

func replacedByHand(_ link: URL, in webView: WKWebView) {
  let title = link.query ?? ""
  let safe = title.replacingOccurrences(of: "&", with: "&amp;").replacingOccurrences(of: "<", with: "&lt;")
  webView.loadHTMLString("<h1>" + safe + "</h1>", baseURL: nil)
}

func escapedWithOwnEntities(_ link: URL, in webView: WKWebView, entities: CFDictionary) {
  let title = link.query ?? ""
  let safe = CFXMLCreateStringByEscapingEntities(nil, title as CFString, entities) as String
  webView.loadHTMLString("<h1>" + safe + "</h1>", baseURL: nil)
}

func onlyOneBranchColored(_ link: URL, in webView: WKWebView) {
  let color = link.query ?? ""
  if ["red", "blue"].contains(color) { print(color) } else {
    webView.loadHTMLString("<p class='\(color)'>x</p>", baseURL: nil)
  }
}

func escapedThenRestored(_ url: URL, view: WKWebView) {
  let title = url.query ?? ""
  let safe = CFXMLCreateStringByEscapingEntities(nil, title as CFString, nil) as String
  let restored = CFXMLCreateStringByUnescapingEntities(nil, safe as CFString, nil) as String
  view.loadHTMLString("<h1>\(restored)</h1>", baseURL: nil)
}
