package fixture

// the largest size
val limit = 10

/** Runs the step. */
fun run() {
    /* then stop */
    step()
    val url = "http://example.com"
}

val note = "text with if (a) { } and 0xab and Suppress"
// a comment with if (a) { } and 0xab

fun named(ready: Boolean) {
    send(null /* name */, 1)
    if (/* either */ ready) step()
    val size = /* bytes */ 4
    val o = /* two
        lines */ null
}
