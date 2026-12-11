import Foundation

// setenv("MODE", value, 1) is only a comment here.
func configureFixed() {
  setenv("MODE", "release", 1)
}

func launchFixed(_ link: URL) throws {
  let raw = link.query ?? ""
  let level = Int(raw) ?? 1
  let process = Process()
  process.executableURL = URL(fileURLWithPath: "/usr/bin/true")
  process.environment = ["LEVEL": "\(level)"]
  try process.run()
}

func describe(_ link: URL) -> String {
  let value = link.query ?? ""
  return "setenv(\"MODE\", value, 1)" + value
}
