import Stencil
import Mustache

func fixed(environment: Environment, name: String) throws -> String {
  try environment.renderTemplate(string: "Hello {{ name }}", context: ["name": name])
}

func loaded(_ link: URL, environment: Environment) throws -> String {
  let name = link.query ?? ""
  return try environment.renderTemplate(name: "greeting.html", context: ["name": name])
}

func counted(_ link: URL) throws -> MustacheTemplate {
  let count = Int(link.query ?? "") ?? 0
  return try MustacheTemplate(string: "{{ a }} \(count)")
}
