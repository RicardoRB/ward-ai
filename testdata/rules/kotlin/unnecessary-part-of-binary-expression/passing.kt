fun check(first: Boolean, second: Boolean): Boolean {
    if (first || second) {
        return true
    }
    return first && !second || second && !first
}

fun calls(next: () -> Boolean): Boolean {
    return next() || next()
}
