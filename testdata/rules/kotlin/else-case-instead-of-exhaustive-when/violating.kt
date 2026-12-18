enum class Color { RED, GREEN }

fun name(color: Color, flag: Boolean): String {
    val text = when (color) {
        Color.RED -> "red"
        Color.GREEN -> "green"
        else -> "other"
    }
    return when (flag) {
        true -> text
        false -> ""
        else -> "unreachable"
    }
}
