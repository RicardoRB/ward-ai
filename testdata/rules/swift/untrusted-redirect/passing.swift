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

func testedOnly(_ req: Request) -> Response {
  if req.query["beta"] == "yes" { return req.redirect(to: "/beta") }
  return req.redirect(to: "/")
}
