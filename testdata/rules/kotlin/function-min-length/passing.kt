package fixture

fun run() {}

fun open(): Int = 1

class Box : Comparable<Box> {
    override fun compareTo(other: Box): Int = 0

    // fun go() {}
    val text = "fun go() {}"
}

interface Shape {
    fun area(): Int
}

actual fun of(): Int = 0

external fun f(): Int
