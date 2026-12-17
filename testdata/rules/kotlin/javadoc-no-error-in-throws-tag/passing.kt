/**
 * Reads the file.
 * @throws IllegalStateException when it is closed
 */
fun read() {}

/**
 * Checks the state.
 * @throws AssertionError when the state is wrong
 */
fun check() {
    throw AssertionError("wrong")
}

fun other() {
    val note = "@throws OutOfMemoryError"
    // @throws OutOfMemoryError
}
