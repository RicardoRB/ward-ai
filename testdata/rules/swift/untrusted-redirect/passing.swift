import Vapor

// req.redirect(to: next) is only a comment here.
func home(_ req: Request) -> Response {
  req.redirect(to: "/home")
}

func byIndex(_ req: Request) -> Response {
  let raw = req.query["page"] ?? ""
  let page = Int(raw) ?? 1
  return req.redirect(to: "/pages/\(page)")
}

func note(_ req: Request) -> String {
  let next = req.query["next"] ?? "/"
  return "req.redirect(to: next)" + next
}

let allowedPaths = ["/a", "/b"]
let namedPages = ["help": "/help", "terms": "/terms"]

func listedRedirect(_ req: Request) -> Response {
  let next = req.query["next"] ?? "/"
  if allowedPaths.contains(next) { return req.redirect(to: next) }
  return req.redirect(to: "/")
}

func guardedRedirect(_ req: Request) -> Response {
  let next = req.query["next"] ?? "/"
  guard allowedPaths.contains(next) else { return req.redirect(to: "/") }
  return req.redirect(to: next)
}

func tabledRedirect(_ req: Request) -> Response {
  let key = req.query["page"] ?? ""
  return req.redirect(to: namedPages[key] ?? "/")
}

func switchedRedirect(_ req: Request) -> Response {
  let key = req.query["page"] ?? ""
  switch key {
  case "/b": return req.redirect(to: key)
  default: return req.redirect(to: "/")
  }
}

func testedOnly(_ req: Request) -> Response {
  if req.query["beta"] == "yes" { return req.redirect(to: "/beta") }
  return req.redirect(to: "/")
}
