import Foundation

func runFromLink(_ url: URL) {
  let command = url.query ?? ""
  system(command)
}
