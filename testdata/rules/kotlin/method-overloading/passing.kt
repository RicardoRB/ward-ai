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

fun Int.describe(): String = toString()
fun Long.describe(): String = toString()
fun Short.describe(): String = toString()
fun Byte.describe(): String = toString()
fun Char.describe(): String = toString()
fun Float.describe(): String = toString()
fun Double.describe(): String = toString()
fun String.describe(): String = toString()
fun Boolean.describe(): String = toString()

class Printer {
    fun Int.show() {}
    fun Long.show() {}
    fun Short.show() {}
    fun Byte.show() {}
    fun Char.show() {}
    fun Float.show() {}
    fun Double.show() {}
    fun show() {}
}
