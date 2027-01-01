package fixture

/**
 * Adds two numbers.
 *
 * @param left the first number
 * @param right the second number
 */
fun add(left: Int, right: Int): Int = left + right

/**
 * Wraps a value.
 *
 * @param T the type of the value
 * @param value the value itself
 */
fun <T> wrap(value: T): List<T> = listOf(value)

// @param second the second number
val text = "@param second the second number"

/**
 * Sets both.
 *
 * @param[first] the first one
 * @param [second] the second one
 */
fun setBoth(first: Int, second: Int) {}
