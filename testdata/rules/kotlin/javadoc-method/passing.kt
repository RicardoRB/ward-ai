/**
 * Adds two numbers.
 * @param a the first
 * @param b the second
 * @return the sum
 */
fun add(a: Int, b: Int): Int = a + b

/**
 * Prints a value.
 * @param value the value
 */
fun show(value: Int) {
    println(value)
}

/** Does nothing. */
fun nothing() {}

open class Base {
    /**
     * Doubles.
     * @param x the number
     * @return twice the number
     */
    open fun twice(x: Int): Int = x * 2
}

class Sub : Base() {
    /** Doubles twice over. */
    override fun twice(x: Int): Int = x * 4
}

/** Always throws. */
fun fail(): Nothing = throw IllegalStateException()

/**
 * Sets both.
 *
 * @param[first] the first one
 * @param [second] the second one
 */
fun set(first: Int, second: Int) {}
