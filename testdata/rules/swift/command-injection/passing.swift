import Foundation

func listFixed() throws {
  let process = Process()
  process.executableURL = URL(fileURLWithPath: "/bin/ls")
  process.arguments = ["-l", "/tmp"]
  try process.run()
}

func countLines(_ url: URL) throws {
  let components = URLComponents(url: url, resolvingAgainstBaseURL: false)
  let raw = components?.queryItems?.first?.value ?? ""
  let count = Int(raw) ?? 10
  let process = Process()
  process.executableURL = URL(fileURLWithPath: "/usr/bin/head")
  process.arguments = ["-n", "\(count)", "/var/log/system.log"]
  try process.run()
}

func notAProcess(_ url: URL) {
  let query = url.query ?? ""
  print(query)
  let task = Task()
  task.arguments = [query]
}

let toolFlags = ["long": "-l", "all": "-a"]

enum ListMode: String {
  case long = "-l"
  case all = "-a"
}

func tableArgument(_ url: URL) throws {
  let raw = url.query ?? ""
  let process = Process()
  process.arguments = [toolFlags[raw] ?? "-h"]
  try process.run()
}

func enumArgument(_ url: URL) throws {
  let raw = url.query ?? ""
  guard let mode = ListMode(rawValue: raw) else { return }
  let process = Process()
  process.arguments = [mode.rawValue]
  try process.run()
}

func listedArgument(_ url: URL) throws {
  let raw = url.query ?? ""
  guard ["status", "log"].contains(raw) else { return }
  let process = Process()
  process.arguments = [raw]
  try process.run()
}

func comparedArgument(_ url: URL) throws {
  let raw = url.query ?? ""
  if raw == "status" || raw == "log" {
    let process = Process()
    process.arguments = [raw]
    try process.run()
  }
}

func rejectedArgument(_ url: URL) throws {
  let raw = url.query ?? ""
  if raw != "status" && raw != "log" { throw URLError(.badURL) }
  let process = Process()
  process.arguments = [raw]
  try process.run()
}

func numberedArgument(_ url: URL) throws {
  let raw = url.query ?? ""
  guard raw.allSatisfy({ $0.isNumber }) else { return }
  let process = Process()
  process.arguments = ["-n", raw]
  try process.run()
}

func filteredArgument(_ url: URL) throws {
  let raw = url.query ?? ""
  let number = raw.filter { $0.isWholeNumber }
  let process = Process()
  process.arguments = ["-n", "\(number)"]
  try process.run()
}

func switchedArgument(_ url: URL) throws {
  let raw = url.query ?? ""
  let process = Process()
  switch raw {
  case "status", "log":
    process.arguments = [raw]
  default:
    return
  }
  try process.run()
}

func chosenArgument(_ url: URL) throws {
  let flag = url.query == "full" ? "-l" : "-1"
  let process = Process()
  process.arguments = [flag]
  try process.run()
}

func mappedArgument(_ url: URL) throws {
  let option: String
  switch url.query ?? "" {
  case "long": option = "-l"
  default: option = "-1"
  }
  let process = Process()
  process.arguments = [option]
  try process.run()
}
