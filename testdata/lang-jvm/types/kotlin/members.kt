package app

import java.util.ArrayList
import java.util.Locale

open class Base(val id: Long) {
  open fun name(): String = "b"
  fun size(): Int { return 1 }
}

interface Named {
  fun label(): String
}

abstract class Shape<T>(val value: T, var flag: Boolean) : Base(1L), Named {
  private val cache: MutableMap<String, Int> = HashMap()
  var count: Int = 0
  override fun name(): String = "s"
  fun area(scale: Double): Double = scale * 2.0
  fun unknownReturn() = 3
  fun block(x: Int) { println(x) }
  fun use(list: ArrayList<String>, arr: Array<String>, n: Int?) {
    val a = list.size
    val b = list.get(0).length
    val c = arr
    for (s in arr) { val t = s.uppercase() }
    val d = value
    val e = flag
    val f = id
    val g = name()
    val h = size()
    val i = area(2.0)
    val j = "x".lowercase(Locale.ROOT)
    val k = 1L + 2
    val l = 1.5f * 2
    val m = 'c'
    val o = 3 * 4.0
    val p = cache.get("k")
    val q = Base(2L).size()
    val r = Base.toString()
    val s2 = count
    val t2 = n
    val u = 1_000
    val v = """raw"""
    val w = "t$a"
    val x = true && false
    val y = a > 1
    val z = this.count
  }
}
