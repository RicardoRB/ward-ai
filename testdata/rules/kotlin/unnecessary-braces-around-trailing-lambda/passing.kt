package fixture

fun f(xs: List<Int>, run: (Int) -> Int) {
    val a = xs.map { it + 1 }
    val b = xs.fold(0) { acc, x -> acc + x }
    val c = xs.map(run)
    val d = xs.fold(0, ::plus)
    val e = apply(callback = { it })
    val g = xs.map({ it }) { it }
    // xs.map({ it + 1 })
    val text = "xs.map({ it + 1 })"
}

fun plus(a: Int, b: Int) = a + b

fun apply(callback: (Int) -> Int) = callback(1)

fun listen(type: String, callback: (Int) -> Unit, capture: Boolean = false) {}

fun register() {
    listen("click", { println(it) })
}
