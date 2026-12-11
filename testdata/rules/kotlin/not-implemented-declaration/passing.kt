package fixture

fun later(): Int = 0

fun body(): Int {
    return 0
}

fun other(value: Int): Int = when (value) {
    0 -> 1
    else -> throw IllegalStateException("why")
}
// fun later(): Int = TODO("later")
val ward1032_0 = "fun later(): Int = TODO(\"later\")"
