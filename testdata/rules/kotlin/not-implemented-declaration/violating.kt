package fixture

fun later(): Int = TODO("later")

fun pick(value: Int): Int = when (value) {
    0 -> 1
    else -> throw NotImplementedError("x")
}
