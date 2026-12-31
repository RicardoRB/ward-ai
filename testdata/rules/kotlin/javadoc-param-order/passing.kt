package fixture

/**
 * Adds two numbers.
 *
 * @param left the first number
 * @param right the second number
 */
fun add(left: Int, right: Int): Int = left + right

/**
 * Only some parameters are described.
 *
 * @param right the second number
 */
fun subtract(left: Int, right: Int): Int = left - right

// @param right before @param left
val text = "@param right before @param left"

/**
 * Sets both.
 *
 * @param[first] the first one
 * @param [second] the second one
 */
fun setBoth(first: Int, second: Int) {}
