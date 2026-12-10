func scale(_ w: Double, _ items: [Int], _ on: Bool) -> Double {
  let t = w * 1.25
  let pick = items[42]
  let both = items[12 + 14]
  let range = 2 ... 12 + 1
  for i in 3 ..< 8 {}
  let packed = Int(w * 255) << 16 | Int(w) << 8
  let fade = on ? 0.1 : 1.5
  if t > 1000000 {
    return 5
  }
  return (t - 24)
}

func corners() -> (Int, Int, Int) {
  return (5, 10, 15)
}

#if compiler(<6.0)
func plain() -> Double { return 6.0 }
#else
func plain() -> Double { return 4.0 }
#endif

class Gauge: Base {
  func read(_ b: Double) -> Double { return b + 2.0 }
}

extension Gauge {
  func twice() -> Int { return Int(3) }
}

struct Unit {
  func volume() -> Int { return 0x10 * 3 }
}
