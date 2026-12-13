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

class Logger : Api {
    override fun log(a: Int) {}
    override fun log(a: String) {}
    override fun log(a: Long) {}
    override fun log(a: Short) {}
    override fun log(a: Byte) {}
    override fun log(a: Char) {}
    override fun log(a: Float) {}
    override fun log(a: Double) {}
}
