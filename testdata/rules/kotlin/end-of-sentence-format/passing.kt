package fixture

/**
 * Adds two numbers.
 *
 * @param left the first number
 */
fun add(left: Int, right: Int): Int = left + right

/** Does this hold? */
val flag = true

/**
 * Wraps a value
 * and gives it back. It never fails.
 */
fun <T> wrap(value: T): List<T> = listOf(value)

/**
 * Lists the options:
 */
val options = 1

/**
 * @return the value
 */
fun value(): Int = 1

// Adds two numbers without a full stop
val text = "/** Adds two numbers without a full stop */"

fun dump() {
    /**
     * 5:VARINT 42
     */
    val bytes = byteArrayOf(0x28, 0x2a)
}
