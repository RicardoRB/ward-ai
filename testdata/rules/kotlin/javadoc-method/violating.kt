/**
 * Adds two numbers.
 * @param a the first
 * @return the sum
 */
fun add(a: Int, b: Int): Int = a + b

/**
 * Says hello.
 * @return the greeting
 */
fun hello(name: String): String = name

/** Might find nothing. */
fun find(): Nothing? = null

/**
 * Sets.
 * @param[other] not this one
 */
fun set(value: Int) {}

/** Fails in its own way. */
fun own(): Nothing = TODO()

class Nothing

/** Adds. @param[b] the second */
fun partly(a: Int, b: Int) {}
