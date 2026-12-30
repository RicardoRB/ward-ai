package fixture

val myValue = 1

const val MAX_VALUE = 2

class A {
    val count = 1
    private val _backing = 2
    val `a name` = 3
}

object Holder {
    val SOME_NAME = 1
}

// val myURLValue = 1
val text = "val myURLValue = 1"

fun locals(): Int {
    val e = 1
    val (a, b) = Pair(2, 3)
    var xY = 4
    return e + a + b + xY
}

val gradle9_5_1 = 1
