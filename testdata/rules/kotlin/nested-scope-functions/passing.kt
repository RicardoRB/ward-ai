package fixture

fun f(a: String, b: String) {
    a.let { println(it) }
    b.apply { println(length) }
    a.let { it.map { x -> x } }
    a.let { b.also(::println) }
    // a.let { b.apply { println(length) } }
    val text = "a.let { b.apply { println(length) } }"
}
