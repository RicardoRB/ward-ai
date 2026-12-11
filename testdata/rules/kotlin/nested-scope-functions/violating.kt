package fixture

fun f(a: String, b: String) {
    a.let {
        b.apply {
            println(length)
        }
    }
    run {
        a.also { println(it) }
    }
}
