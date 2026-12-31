package fixture

/**
 * Adds two numbers; write `@param left` for the first one.
 * The mail user@example.org is not a tag.
 *
 * @param left the first number
 * @param right the second number
 * @return the sum
 */
fun add(left: Int, right: Int): Int = left + right

// sum @param left and @param right
val note = "sum @param left and @param right"

/**
 * Adds <!-- as the @return tag says --> numbers, <!-- on
 * two lines @param too --> at once.
 */
fun hidden() {}
