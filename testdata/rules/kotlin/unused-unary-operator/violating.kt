package fixture

fun sum(): Int {
    val a = 1 + 2
    + 3
    return a
}

class Totals {
    fun add(a: Int, b: Int): Int {
        val sum = a
        + b
        return sum
    }

    fun drop(values: List<Int>) = values.map {
        val step = 2
        - step
        it
    }
}

fun plain(x: Any) {
    -x
    println()
}
