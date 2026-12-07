package example

fun classify(value: Any, strict: Boolean): String =
    when (value) {
        is String if value.isEmpty() -> "empty"
        is String -> "text"
        else if strict -> "strict"
        else if value is Int && value > 0 -> "positive"
        else -> "other"
    }

fun noSubject(count: Int, strict: Boolean): Int =
    when {
        count > 1 -> 2
        else if strict -> 1
        else
            if (count < 0) -> -1
        else -> 0
    }

val computed: Int = run {
    val result = when (val current = readValue()) {
        is Int -> current
        else if flag() -> 0
        else -> 1
    }
    result
}
