fun check(first: Boolean, second: Boolean): Boolean {
    if (first || second || first) {
        return true
    }
    return first && second && !second && second
}
