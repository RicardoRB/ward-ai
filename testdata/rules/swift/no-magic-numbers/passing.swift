let base = 123

struct Limits {
  static let bar: Double = 0.123
  var count: Int = 132
  let ratio = -2.5
}

func fine(_ b: Int, _ array: [Int], _ opacity: Double = 0.3) -> Int {
  let width = 1_000.000_01
  let first = array[0] + array[1]
  let percent = Double(b) / 100.0
  let x = 1 << 2
  let y = 2 >> 2
  let bits = b >> 3
  let r = 2 ..< 12
  let up = ...12
  let from = 12...
  let (lo, hi) = (400, 599)
  let pair = (5, 10)
  let notFound = (statusCode: 404, description: "Not Found", isError: true)
  let negative = -2
  let combo = [x, y, -1]
  print("9999")
  // array[1337]
  return b + 1
}

enum Code: Int {
  case positive = 2
  case negative = -2
}

@available(iOS 13, *)
func version() {
  if #available(iOS 13, OSX 10.10, *) {
    return
  }
}

#if compiler(<6.0) && compiler(>4.0)
let flagged = 1
#elseif compiler(<3.0)
let other = 2
#endif

let color = UIColor(red: 0.6, green: 1.0, blue: 0.2, alpha: 0.52)
let shaded = UIColor.init(hue: 0.2, saturation: 0.8, brightness: 0.7, alpha: 0.5)
let literal = #colorLiteral(red: 0.7, green: 0.7, blue: 0.7, alpha: 1)

#Preview { ContentView(value: 5) }

@Test func addsUp() {
  let _ = 2 + 2
}

@Suite struct Cases {
  func helper() {
    let _ = 2 + 2
  }
}

class Checks {
  @Test func pairs() {
    let _ = 3 + 4
  }
}

class FooTests: XCTestCase {
  let bar = array[42]

  class Bar {
    let inner = array[42]
  }
}

extension LaterTests {
  func a() -> Int { return Int(3) }
}

class LaterTests: XCTestCase {}

struct Totals {
    @Testing.Test func adds() {
        check(count * 3600)
    }
}
