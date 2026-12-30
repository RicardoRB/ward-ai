import WebKit

func fixed(in webView: WKWebView) {
  webView.loadHTMLString("<h1>Welcome</h1>", baseURL: nil)
}

func counted(_ link: URL, in webView: WKWebView) {
  let raw = link.query ?? ""
  let count = Int(raw) ?? 0
  webView.loadHTMLString("<p>\(count) items</p>", baseURL: nil)
}

func notAWebView(_ link: URL, log: Logger) {
  let title = link.query ?? ""
  log.loadHTMLString("<h1>" + title + "</h1>", baseURL: nil)
}

func escapedByThePlatform(_ link: URL, in webView: WKWebView) {
  let title = link.query ?? ""
  let safe = CFXMLCreateStringByEscapingEntities(nil, title as CFString, nil) as String
  webView.loadHTMLString("<h1>" + safe + "</h1>", baseURL: nil)
}

func colored(_ link: URL, in webView: WKWebView) {
  let color = link.query ?? ""
  guard ["red", "blue"].contains(color) else { return }
  webView.loadHTMLString("<p class='\(color)'>x</p>", baseURL: nil)
}
