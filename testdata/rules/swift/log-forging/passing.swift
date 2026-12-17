import Foundation
import Logging

// logger.info("login attempt for \(user)") is only a comment here.
func recordFixed(logger: Logger) {
  logger.info("login attempt")
}

func recordCount(_ link: URL, logger: Logger) {
  let raw = link.query ?? ""
  let count = Int(raw) ?? 0
  logger.info("seen \(count) times")
  let note = "logger.info(\"login attempt for \\(user)\")"
  _ = note
}
