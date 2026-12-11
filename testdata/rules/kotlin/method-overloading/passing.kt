package fixture

class Formatter {
    fun format(a: Int, b0: Int) {}
    fun format(a: Int, b1: Int) {}
    fun format(a: Int, b2: Int) {}
    fun format(a: Int, b3: Int) {}
    fun format(a: Int, b4: Int) {}
    fun format(a: Int, b5: Int) {}
    fun other() {}
}

class Second {
    fun format(a: Int) {}
}

val text = "fun format() {}"
// fun format() {}
