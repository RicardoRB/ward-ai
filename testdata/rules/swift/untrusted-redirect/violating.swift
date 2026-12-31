import Vapor

func login(_ req: Request) -> Response {
  let next = req.query["next"] ?? "/"
  return req.redirect(to: next)
}

func open(_ link: URL, _ webView: WKWebView) {
  let page = URLComponents(url: link, resolvingAgainstBaseURL: false)?.queryItems?.first?.value ?? ""
  webView.load(URLRequest(url: URL(string: page)!))
}

func redirectOutsideTheBranch(_ req: Request) -> Response {
  let next = req.query["next"] ?? "/"
  if ["/a", "/b"].contains(next) { print("known") }
  return req.redirect(to: next)
}

func redirectTheUnknownKey(_ req: Request) -> Response {
  let key = req.query["page"] ?? ""
  return req.redirect(to: ["help": "/help"][key] ?? key)
}

func redirectByDefault(_ req: Request) -> Response {
  let key = req.query["page"] ?? ""
  switch key {
  case "/b": return req.redirect(to: "/b")
  default: return req.redirect(to: key)
  }
}

func listFromTheRequest(_ req: Request) -> Response {
  let next = req.query["next"] ?? "/"
  let allowed = [req.query["also"] ?? "/"]
  guard allowed.contains(next) else { return req.redirect(to: "/") }
  return req.redirect(to: next)
}
