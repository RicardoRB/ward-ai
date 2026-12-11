import Foundation
import Logging

func record(_ link: URL, logger: Logger) {
  let user = link.query ?? ""
  logger.info("login attempt for \(user)")
}

func audit(_ req: Request) {
  let name = req.query["name"] ?? ""
  req.logger.warning("unknown name \(name)")
}

func legacy(_ link: URL) {
  let agent = link.fragment ?? ""
  NSLog("agent: " + agent)
}
