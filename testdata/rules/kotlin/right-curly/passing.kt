package fixture

fun f(a: Boolean) {
    if (a) {
        println(1)
    } else {
        println(2)
    }
    try {
        println(3)
    } catch (e: Exception) {
        println(4)
    } finally {
        println(5)
    }
    when (a) {
        true -> {
            println(1)
        }
        else -> println(2)
    }
    if (a) println(1)
    else println(2)
    // }
    // else {
    val text = "}\nelse {"
}

fun g(a: Boolean, lexer: Lexer): Int =
    if (a) lexer.require(a) { "message" }
    else lexer.require(!a) { "other" }

fun h(a: Boolean) = if (a) println(1)
else println(2)
