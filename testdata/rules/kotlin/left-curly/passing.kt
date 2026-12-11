package fixture

class A {
    fun f() {
        if (true) {
            println()
        } else {
            println(1)
        }
    }

    fun g() { println() }

    fun h(xs: List<Int>) = xs.map
    { it + 1 }

    // fun x()
    // {
    val text = "fun x()\n{"
}
