package fixture

/**
 * Adds two numbers.
 *
 * @param left the first number
 * @param right the second number
 * @return the sum
 * @see subtract
 */
fun add(left: Int, right: Int): Int = left + right

/** Counts. */
fun count(): Int = 0

/*
 * @return the count
 * @param ignored a plain block comment
 */
fun total(): Int = 0

// @return the count, written before @param
val text = "@return the count, written before @param"
