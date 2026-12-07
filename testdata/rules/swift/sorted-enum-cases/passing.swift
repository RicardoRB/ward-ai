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
