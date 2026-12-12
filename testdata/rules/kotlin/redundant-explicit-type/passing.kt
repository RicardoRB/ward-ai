package fixture

val top: Int = 1
class Holder {
    val member: String = "x"
}
fun f() {
    val a: Long = 1
    val b: Any = "x"
    val c: Number = 1
    val d: Short = 1
    val s: CharSequence = "s"
    val n: Int? = 1
    val l: List<Int> = listOf()
    val i = 1
    // val z: Int = 1
    val text = "val z: Int = 1"
}

interface Named {
    val serialName: String
}

object Described : Named {
    override val serialName: String = "described"
}

fun inner() {
    val box = object : Named {
        override val serialName: String = "inner"
    }
    println(box)
}
