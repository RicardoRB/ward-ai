fun sum(list: List<Int>): Int {
  var total = 0
  list.forEach {
    if (it < 0) return@forEach
    total += it
  }
  outer@ for (i in list) {
    for (j in list) {
      if (i == j) continue@outer
      if (i > j) break@outer
    }
  }
  return total
}
