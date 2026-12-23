package fixture

data class Pair2(val a: Int, val b: Int) {
    override fun toString(): String = "$a-$b"
    fun toList(): List<Int> = listOf(a, b)
    val sum: Int get() = a + b
}
class Plain(val a: Int) {
    fun double(): Int = a * 2
}
// data class Commented(val a: Int) { fun f() {} }
val text = "data class Texted(val a: Int) { fun f() {} }"
object Helpers {
    fun twice(value: Int): Int = value * 2
}
interface Pool {
    fun take(): Int
    fun release(value: Int)
}
expect object Buffers {
    fun open(): Int
}
class Holder {
    fun count(): Int = 0
}

data class Parsed(val first: Int) {
    companion object {
        fun parse(text: String): Parsed = Parsed(text.length)
    }
}
data class Named(val name: String) {
    companion object Factory {
        fun empty(): Named = Named("")
    }
    object Defaults {
        fun name(): String = "a"
    }
}
