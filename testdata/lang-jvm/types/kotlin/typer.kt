package app
import java.util.Objects
class User(val name: String, var age: Int = 3) {
  val tag: String = "t"
  fun run(items: List<String>): Boolean {
    val v = name.length
    val s = Objects.equals(name, "x")
    val u = User("a")
    val w = u.name
    val first = items.get(0)
    val sum = v + 1
    val text = "a" + v
    for (q in items) { val z = q.trim() }
    return s
  }
}
