package fixture

fun pair(x: Int): Int {
  if (x > 0) return 1
  return 2
}

fun noReturn(x: Int) {
  println(x)
}

fun expression(x: Int): Int = if (x > 0) 1 else 2

fun inLambdas(items: List<Int>): Int {
  items.forEach {
    if (it < 0) return@forEach
    if (it == 0) return@forEach
    if (it > 9) return@forEach
  }
  return items.size
}

class Point(private val x: Int) {
  override fun equals(other: Any?): Boolean {
    if (other == null) return false
    if (other === this) return true
    return other.hashCode() == x
  }
}
