fun pick(flag: Boolean, value: Int): Int {
    val chosen = if (flag) value else -value
    if (value > 10) {
        return chosen
    } else if (value < 0) {
        return 0
    }
    return when (value) {
        1, 2 -> chosen
        in 3..5 -> chosen * 2
        else -> chosen + 1
    }
}

fun classify(input: Any?): String {
    when {
        input == null -> return "none"
        input is String && input.isEmpty() -> return "empty"
        input is Int || input is Long -> return "number"
    }
    val text = input?.toString() ?: "unknown"
    return text
}
