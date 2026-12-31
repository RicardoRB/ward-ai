package fixture

val limit = 10 // the largest size

fun run() {
    step() /* then stop */
}

fun ends() {
    stop() /* first */ /* second */
}

fun closers() {
    run { stop() /* done */ }
}
