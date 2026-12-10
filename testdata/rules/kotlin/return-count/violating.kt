package fixture

fun sign(x: Int): Int {
  if (x > 0) return 1
  if (x < 0) return 2
  return 3
}

fun notify(items: List<String>) {
  for (item in items) {
    if (item.isEmpty()) return
    if (item == "stop") return
  }
  if (items.size > 3) return
}

class Holder {
  fun pick(flag: Boolean, other: Boolean): String {
    if (flag) return "a"
    if (other) return "b"
    return "c"
  }
}
