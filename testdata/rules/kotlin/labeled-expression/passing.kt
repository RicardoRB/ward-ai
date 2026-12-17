class Counter {
  fun run(list: List<Int>): Int {
    var total = 0
    for (i in list) {
      if (i < 0) continue
      if (i > 100) break
      total += i
    }
    list.forEach {
      if (it > 0) total += it
    }
    val self = this@Counter
    return total + self.hashCode()
  }

  @Deprecated("old")
  fun old() = Unit

  inner class Inner {
    fun outerName() = super@Counter.toString()
  }
}
// if (it < 0) return@forEach
val ward1032_0 = "if (it < 0) return@forEach"
