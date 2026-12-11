package fixture

fun f(a: A?) {
    val r = a?.b?.c
    val s = a?.b.c?.d
    val u = a.b.c.d
    val text = "a?.b?.c?.d"
    // a?.b?.c?.d
}
