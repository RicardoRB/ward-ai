import Foundation

func configure(_ link: URL) {
  let value = link.query ?? ""
  setenv("MODE", value, 1)
}

func launch(_ link: URL) throws {
  let extra = URLComponents(url: link, resolvingAgainstBaseURL: false)?.queryItems?.first?.value ?? ""
  let process = Process()
  process.executableURL = URL(fileURLWithPath: "/usr/bin/true")
  process.environment = ["EXTRA": extra]
  try process.run()
}
