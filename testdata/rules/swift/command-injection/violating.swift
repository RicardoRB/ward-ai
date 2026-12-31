import Foundation

func openLink(_ url: URL) throws {
  let components = URLComponents(url: url, resolvingAgainstBaseURL: false)
  let target = components?.queryItems?.first?.value ?? ""
  let process = Process()
  process.executableURL = URL(fileURLWithPath: "/usr/bin/env")
  process.arguments = [target]
  try process.run()
}

func runFromLink(_ url: URL) {
  let command = url.query ?? ""
  system(command)
}

func runFromRequest(_ req: Request) throws {
  let tool = req.parameters.get("tool") ?? ""
  try Process.run(URL(fileURLWithPath: tool), arguments: [])
}

func runWithOption(_ url: URL) throws {
  var option = "-l"
  if let given = URLComponents(url: url, resolvingAgainstBaseURL: false)?.query {
    option = given
  }
  let process = Process()
  process.launchPath = "/bin/ls"
  process.arguments = [option, "/tmp"]
  try process.run()
}

let knownTools = ["status", "log"]

func tableWithFallback(_ url: URL) {
  let raw = url.query ?? ""
  let process = Process()
  process.arguments = [["long": "-l"][raw] ?? raw]
}

func tableOfTheLink(_ url: URL) {
  let raw = url.query ?? ""
  let table = ["long": raw]
  let process = Process()
  process.arguments = [table["long"] ?? "-h"]
}

func checkOnOnePath(_ url: URL, strict: Bool) {
  let raw = url.query ?? ""
  if strict {
    guard ["status", "log"].contains(raw) else { return }
  }
  let process = Process()
  process.arguments = [raw]
}

func checkThatStays(_ url: URL) {
  let raw = url.query ?? ""
  if !["status", "log"].contains(raw) { print("unknown") }
  let process = Process()
  process.arguments = [raw]
}

func changedAfterTheCheck(_ url: URL) {
  var raw = url.query ?? ""
  guard raw == "status" else { return }
  raw = url.fragment ?? ""
  let process = Process()
  process.arguments = [raw]
}

func listOfTheLink(_ url: URL) {
  let raw = url.query ?? ""
  let knownTools = url.pathComponents
  guard knownTools.contains(raw) else { return }
  let process = Process()
  process.arguments = [raw]
}

func wordsAreCommands(_ url: URL) {
  let raw = url.query ?? ""
  guard raw.allSatisfy({ $0.isLetter }) else { return }
  let process = Process()
  process.arguments = ["-c", raw]
}

func oneOfTwoAlternatives(_ url: URL) {
  let raw = url.query ?? ""
  guard raw == "status" || raw.hasPrefix("log") else { return }
  let process = Process()
  process.arguments = [raw]
}

func textOfTwoValues(_ url: URL) {
  let first = url.query ?? ""
  let second = url.fragment ?? ""
  guard first == "status" else { return }
  let process = Process()
  process.arguments = ["\(first) \(second)"]
}

func fallingIntoTheCase(_ url: URL) {
  let raw = url.query ?? ""
  let process = Process()
  switch url.path {
  default:
    print("")
  }
  switch raw {
  case let other where other.isEmpty:
    fallthrough
  case "status":
    process.arguments = [raw]
  default:
    process.arguments = [raw]
  }
}

func branchOfTheLink(_ url: URL) {
  let raw = url.query ?? ""
  let flag = raw == "full" ? "-l" : raw
  let process = Process()
  process.arguments = [flag]
}

func checkedInOneBuildOnly(_ url: URL) {
  let raw = url.query ?? ""
  #if DEBUG
  guard raw == "status" else { return }
  #endif
  let process = Process()
  process.arguments = [raw]
}

func leavesInOneBuildOnly(_ url: URL) {
  let raw = url.query ?? ""
  if raw != "status" {
    #if DEBUG
    return
    #endif
  }
  let process = Process()
  process.arguments = [raw]
}

func changedByReference(_ url: URL, raw: inout String) {
  guard raw == "status" else { return }
  raw = url.query ?? ""
  let process = Process()
  process.arguments = [raw]
}

func closureAccumulator(_ url: URL) {
  let process = Process()
  _ = [url.query ?? ""].reduce(into: "status") { total, next in
    guard total == "status" else { return }
    total += url.query ?? next
    process.arguments = [total]
  }
}

func mutableList(_ url: URL) {
  let raw = url.query ?? ""
  let names: NSMutableArray = ["status"]
  names.add(raw)
  guard names.contains(raw) else { return }
  let process = Process()
  process.arguments = [raw]
}

struct Runner {
  func run(_ url: URL) {
    let raw = url.query ?? ""
    guard knownTools.contains(raw) else { return }
    let process = Process()
    process.arguments = [raw]
  }
}

extension Runner {
  var knownTools: [String] { [URL(string: "x:?y")?.query ?? ""] }
}

enum LooseMode: StringLike {
  case long
}

func looseRawValue(_ url: URL) throws {
  let mode = LooseMode(rawValue: url.query ?? "")!
  let task = Process()
  task.arguments = [mode.rawValue]
}
