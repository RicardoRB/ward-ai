package fixture

/**
 * Adds two numbers
 *
 * @param left the first number
 */
fun add(left: Int, right: Int): Int = left + right

/** Reads the name without a closing mark */
val name = "x"

/**
 * Wraps a value
 * and gives it back
 */
fun <T> wrap(value: T): List<T> = listOf(value)
