import Stencil
import Mustache

func render(_ link: URL, environment: Environment) throws -> String {
  let text = link.query ?? ""
  return try environment.renderTemplate(string: "Hello " + text, context: [:])
}

func compile(_ req: Request) throws -> Template {
  let body = req.query.get("body") ?? ""
  return Template(templateString: body)
}

func mustache(_ link: URL) throws -> MustacheTemplate {
  let text = link.fragment ?? ""
  return try MustacheTemplate(string: text)
}
