import Foundation

let first = 0
var second = 1

var third = 2

let multi = 1 +
  third
let after = 5

class Box {
  var count = 0
  let size = 1

  @objc func reset() {}

  var total: Int {
    let local = 0
    return local
  }

  func read() -> Int {
    let value = 1
    return value
  }

  @available(*, deprecated)
  @Wrapper
  var flag = false

  // explains the method
  func write() {}

  var name = ""
  /* a block
     comment */
  func describe() {}
}

#warning("later")
let warned = 0
#warning("again")
let again = 1

let run = {
  let inside = 1
  return inside
}

#if os(macOS)
let mac = 0

func platform() {}
#endif

func local() {
  #if DEBUG
  let debug = 1
  print(debug)
  #endif
}
