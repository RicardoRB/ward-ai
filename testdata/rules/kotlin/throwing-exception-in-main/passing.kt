package fixture

fun helper(value: Int): Int {
    if (value < 0) {
        throw IllegalArgumentException("negative")
    }
    return value
}
fun main() {
    // throw IllegalStateException()
    val text = "throw IllegalStateException()"
    println(text)
}
