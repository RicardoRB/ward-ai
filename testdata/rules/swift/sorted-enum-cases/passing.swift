enum Direction {
  case east, north
  case south
  case west
}

enum Folded {
  case apple, Banana, cherry
}

@frozen
enum Frozen {
  case b
  case a
}

enum Letters: Int {
  case a = 1
  case b = 2
}

enum Single {
  case only
}

enum Lifecycle: Int, Comparable {
  case placed, preparing
  case ready
  case completed

  static func < (lhs: Lifecycle, rhs: Lifecycle) -> Bool { lhs.rawValue < rhs.rawValue }
}

enum Byte: UInt8 {
  case high = 5
  case low = 6
}
