fun check(a: String, b: String, i: Int, j: Int) {
    val same = a == b
    val diff = a != b
    val other = i === j
}

fun handlers(f: () -> String, g: () -> String) {
    val same = f === g
}
