enum class Color { RED, GREEN, BLUE }

fun name(color: Color, number: Int, flag: Boolean): String {
    val text = when (color) {
        Color.RED -> "red"
        Color.GREEN -> "green"
        else -> "other"
    }
    val digit = when (number) {
        1 -> "one"
        else -> "many"
    }
    return when (flag) {
        true -> text
        else -> digit
    }
}

fun all(color: Color): String = when (color) {
    Color.RED -> "red"
    Color.GREEN -> "green"
    Color.BLUE -> "blue"
}
